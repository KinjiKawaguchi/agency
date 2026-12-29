package agency.android.client.node

import agency.android.client.inbox.*
import agency.android.client.inbox.explanation.PAGE_LIBRARY_LIMIT_BYTES
import agency.android.client.inbox.explanation.PageLibraryClient
import agency.android.client.held.HeldApprovalClient
import agency.android.client.held.HeldApprovals
import agency.android.client.organization.claims.SeatClaims
import agency.android.client.organization.claims.SeatClaimsClient
import agency.android.client.inbox.explanation.withoutPage
import agency.android.client.metrics.METRICS_PERIODS
import agency.android.client.metrics.MetricsRead
import agency.android.client.metrics.readMetrics
import agency.android.client.notices.*
import agency.android.client.organization.OrganizationClient
import agency.android.client.organization.plugins.*
import agency.android.client.pairing.*
import agency.android.client.talk.ConversationClient
import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*

/** Client API only. Admission and the hardware key's custody check belong to the platform adapter. */
class NodeClient internal constructor(private val transport: NodeTransport, private val release: AppRelease) {
    constructor(address: NodeAddress, release: AppRelease) : this(HttpNodeTransport(address), release)

    companion object {
        /** The platform supplies a protected credential for this exact HTTPS home node. */
        fun admitted(address: NodeAddress, release: AppRelease, token: String): NodeClient {
            requireNode(address.origin.startsWith("https://"), Failure.INVALID_ADDRESS)
            return NodeClient(AdmittedTransport(HttpNodeTransport(address), token), release)
        }
    }

    private val headers = mapOf("x-agency-client" to release.header, "x-agency-client-api" to "1")

    fun about(): About = decode<About>(get("/api/about")).also { it.check(release) }

    /** The node's version, for the settings: the same answer as [about], with the same compatibility check. */
    fun nodeVersion(): String = about().nodeVersion()

    /** Recreate after admission changes; all reads remain on this home's transport. */
    fun organizations(): OrganizationClient = OrganizationClient(about().capabilities.toSet(), me(), writeChannel()) {
        path -> transport.exchange(path, headers, null)
    }

    private fun writeChannel() = object : WriteChannel {
        override fun session(): NodeResponse = transport.exchange("/api/session", headers, null)
        override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse =
            transport.send(method, path, headers + ("x-agency-token" to token), body)
    }

    fun inbox(): InboxSnapshot {
        val capabilities = about().capabilities
        val richRequests = "richRequests" in capabilities
        val requestPages = "requestPages" in capabilities
        val me = me().offeredApprovals(capabilities)
        // Before the teams: a decision a team takes between the two reads is then still held as queued here, and is not offered again.
        val log = decode<DecisionLogWire>(get("/api/decisions?limit=$RECENT_DECISIONS"))
        val teams = me.orgs.flatMap { org -> org.teams.map { team ->
            decode<TeamSnapshot>(get("/api/orgs/${pathId(org.id)}/teams/${pathId(team.id)}/view"))
                .also { requireNode(it.view.org == org.id && it.view.team == team.id) }
                .let { snapshot -> snapshot.copy(view = snapshot.view.copy(requests = snapshot.view.requests.map {
                    it.copy(explanation = if (!richRequests) null else if (requestPages) it.explanation else withoutPage(it.explanation))
                })) }
        } }
        return InboxSnapshot(me, teams, refusedLater(log, me), queuedSends(log))
    }

    /** The libraries of a request's page, from this home node; none when the node does not list `requestPages`. Recreate it when admission changes. */
    fun pageLibraries(): PageLibraryClient? =
        if ("requestPages" in about().capabilities) PageLibraryClient { path -> transport.bytes(path, headers, PAGE_LIBRARY_LIMIT_BYTES) } else null

    fun devices(): DeviceList = decode(get("/api/devices"))

    /** The account's signed changes of its devices, sent to this home node; recreate it when admission changes. */
    fun deviceChanges(): DeviceChanges = DeviceChangeClient(writeChannel())

    /**
     * The approval of a held change, only where the owner's session is on a node that lists `heldApprovals` or gives `rootApprovals`: none toward an older node, and none for a guest.
     * The node's capabilities are read only when `/api/me` does not already say it.
     */
    fun heldApprovals(): HeldApprovals? {
        val viewer = me()
        if (viewer.isGuest) return null
        val isOffered = viewer.takesHeldApprovals || viewer.offeredApprovals(about().capabilities).takesHeldApprovals
        return if (isOffered) HeldApprovalClient({ path -> transport.exchange(path, headers, null) }, writeChannel()) else null
    }

    /** A node that lists the name takes approvals, whether or not it gives the list; a guest is offered none either way. */
    private fun Me.offeredApprovals(capabilities: List<String>): Me =
        if (isGuest || "heldApprovals" !in capabilities) this else copy(takesHeldApprovals = true)

    /** The account's newest decisions as the count of undelivered ones reads them; a log that cannot be read whole is a failure, never a count of some. */
    fun decisionLog(): DecisionLog = readDecisionLog(get("/api/decisions?limit=$MOST_LOGGED_DECISIONS"))

    /**
     * The plugins the node can run, the owner's alone. A guest is not asked, and a node that answers 403 (the viewer is not the owner) or 404 (a node without the route) has none to give: that is
     * remembered for this client, so that it is not asked again, and a refusal of the owner's route is never taken for the end of the sign-in.
     */
    fun plugins(): PluginListRead {
        if (pluginsDenied.get()) return PluginListRead.Denied
        if (me().isGuest) return deniedPlugins()
        val response = transport.exchange("/api/plugins", headers, null)
        return if (response.status == 403 || response.status == 404) deniedPlugins() else PluginListRead.Ready(readPluginEntries(accepted(response)))
    }

    /**
     * The node's own measurements over the last `days` days (one of [METRICS_PERIODS]), the owner's alone. A guest is not asked, and a node that answers 403 (the viewer is not the owner) has none
     * to give: that is remembered for this client, so that it is not asked again, and a refusal of the owner's route is never taken for the end of the sign-in. A node that answers 404 does not
     * measure: that is an answer, and it is asked again for another period.
     */
    fun metrics(days: Int): MetricsRead {
        require(days in METRICS_PERIODS)
        if (metricsDenied.get()) return MetricsRead.Denied
        if (me().isGuest) return deniedMetrics()
        val response = transport.exchange("/api/metrics?days=$days", headers, null)
        return when (response.status) {
            403 -> deniedMetrics()
            404 -> MetricsRead.Unmeasured
            else -> MetricsRead.Ready(readMetrics(accepted(response)))
        }
    }

    private val metricsDenied = java.util.concurrent.atomic.AtomicBoolean(false)
    private fun deniedMetrics(): MetricsRead { metricsDenied.set(true); return MetricsRead.Denied }

    private val pluginsDenied = java.util.concurrent.atomic.AtomicBoolean(false)
    private fun deniedPlugins(): PluginListRead { pluginsDenied.set(true); return PluginListRead.Denied }

    /** The owner's claim links and the claims that wait, bound to the admitted account; recreate it when admission changes. */
    fun seatClaims(): SeatClaims = SeatClaimsClient(me(), { path -> transport.exchange(path, headers, null) }, writeChannel())

    /** Turns a plugin on or off, bound to the admitted account; recreate it when admission changes. */
    fun pluginSwitches(): PluginSwitches = PluginSwitchClient(me(), writeChannel())

    /**
     * The browsers and the apps the node sends notices to, for the account's own member (the app asks none for a guest). A node without Web Push, or without push to apps, answers 404 for that list: it sends nowhere of that kind, which is
     * an answer and not a failure.
     */
    fun destinations(): DestinationList = readDestinations(listOrNone("/api/push/subscriptions"), listOrNone("/api/push/tokens"))

    /** A talk session bound to the admitted account; recreate it when admission changes. */
    fun conversations(): ConversationClient {
        val capabilities = about().capabilities.toSet()
        val viewer = me()
        return ConversationClient(capabilities, !viewer.isGuest, viewer.account.id, { path -> transport.exchange(path, headers, null) }) { path, body ->
            val first = writeRequest(path, body)
            if (isStaleToken(first)) writeRequest(path, body) else first
        }
    }

    /** Call only with the identity of a platform key whose hardware custody was checked. */
    fun requestHardwareDevice(label: String, identity: PairingIdentity): DeviceRequest {
        val checkedLabel = deviceLabel(label)
        requireNode("deviceCustody" in about().capabilities, Failure.CUSTODY_UNSUPPORTED)
        val body = wireJson.encodeToString(DeviceRequestInput(checkedLabel, identity.publicKey, "hardware"))
        val first = writeRequest("/api/devices/requests", body)
        val response = if (isStaleToken(first)) writeRequest("/api/devices/requests", body) else first
        val request = decode<DeviceRequest>(accepted(response))
        request.check(identity)
        requireNode(request.custody == "hardware", Failure.PAIRING_MISMATCH)
        return request
    }

    /** The node's clock is used once, before signing; retries keep that original time. */
    fun decisionTime(): java.time.Instant = try {
        java.time.Instant.parse(decode<Session>(get("/api/session")).now)
    } catch (failure: NodeFailure) { throw failure }
    catch (_: Exception) { throw NodeFailure(Failure.INVALID_RESPONSE) }

    /** A 2xx means this node has the decision, regardless of its background delivery state. */
    fun sendDecision(submission: SignedDecisionSubmission): DecisionReply {
        val first = writeRequest(submission.path, submission.body)
        val response = if (isStaleToken(first)) writeRequest(submission.path, submission.body) else first
        return DecisionReply(response.status, nodeError(response.body), response.retryAfterSeconds)
    }

    private fun me(): Me {
        val element = decode<JsonObject>(get("/api/me"))
        val isGuest = "guest" in element
        // Presence, including null or an unknown shape, removes owner-only data.
        val readable = if (isGuest) JsonObject(element - "rootChanges" - "rootApprovals") else element
        val wire = decode<MeWire>(readable.toString())
        val takesApprovals = !isGuest && element["rootApprovals"] is JsonArray
        val hidesTitles = (element["hidesTitles"] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull == true
        return Me(wire.account, wire.orgs, if (isGuest) emptyList() else wire.rootChanges.orEmpty(), isGuest, takesApprovals, hidesTitles,
            teamNodes = if (isGuest) null else readTeamNodeNotices(element))
    }

    private fun writeRequest(path: String, body: String): NodeResponse {
        val response = transport.exchange("/api/session", headers, null)
        if (response.status !in 200..299) return response
        val session = decode<Session>(response.body)
        requireNode(session.writeToken.isNotEmpty() && session.writeToken.length <= 4096 &&
            session.writeToken.all { it in '!'..'~' })
        return transport.exchange(path, headers + ("x-agency-token" to session.writeToken), body)
    }

    private fun get(path: String): String = accepted(transport.exchange(path, headers, null))

    /** The body of a list the node serves, or none when the node answers 404 (it has no such list). */
    private fun listOrNone(path: String): String? = transport.exchange(path, headers, null).let { if (it.status == 404) null else accepted(it) }

    private fun isStaleToken(response: NodeResponse): Boolean = response.status == 403 &&
        runCatching { decode<ErrorBody>(response.body).error == STALE_WRITE_TOKEN }.getOrDefault(false)

    private fun accepted(response: NodeResponse): String {
        requireNode(response.status !in 300..399 && response.status !in setOf(401, 403), Failure.NOT_ADMITTED)
        requireNode(response.status in 200..299, Failure.REJECTED)
        return response.body
    }
}

/** The node's refusal of a write token it does not hold: the one 403 a write is sent again for, once (`GET /api/session` gives the new one). */
internal const val STALE_WRITE_TOKEN = "missing or wrong write token"

internal val wireJson = Json { ignoreUnknownKeys = true }

internal inline fun <reified T> decode(body: String): T = try {
    wireJson.decodeFromString<T>(body)
} catch (_: SerializationException) {
    throw NodeFailure(Failure.INVALID_RESPONSE)
} catch (_: IllegalArgumentException) {
    throw NodeFailure(Failure.INVALID_RESPONSE)
}

@Serializable private data class Session(val writeToken: String, val now: String? = null)
@Serializable private data class ErrorBody(val error: String)
