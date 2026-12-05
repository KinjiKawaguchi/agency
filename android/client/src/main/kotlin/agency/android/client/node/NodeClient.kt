package agency.android.client.node

import agency.android.client.inbox.*
import agency.android.client.organization.OrganizationClient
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

    /** Recreate after admission changes; all reads remain on this home's transport. */
    fun organizations(): OrganizationClient = OrganizationClient(about().capabilities.toSet(), me()) {
        path -> transport.exchange(path, headers, null)
    }

    fun inbox(): InboxSnapshot {
        val richRequests = "richRequests" in about().capabilities
        val me = me()
        val teams = me.orgs.flatMap { org -> org.teams.map { team ->
            try {
                decode<TeamSnapshot>(get("/api/orgs/${pathId(org.id)}/teams/${pathId(team.id)}/view"))
                    .also { requireNode(it.view.org == org.id && it.view.team == team.id) }
                    .let { snapshot -> if (richRequests) snapshot else snapshot.copy(view = snapshot.view.copy(
                        requests = snapshot.view.requests.map { it.copy(explanation = null) })) }
            } catch (failure: NodeFailure) {
                if (failure.reason in setOf(Failure.TRANSPORT, Failure.NOT_ADMITTED, Failure.REJECTED)) {
                    unreadableTeam(org, team, failure)
                } else {
                    throw failure
                }
            }
        } }
        return InboxSnapshot(me, teams)
    }

    private fun unreadableTeam(org: Org, team: Team, error: Throwable): TeamSnapshot = TeamSnapshot(
        view = TeamView(org.id, team.id, team.label, emptyList(), emptyList()), mine = emptyList(),
        waitingOnViewer = emptyList(), source = SnapshotSource("unknown", error = error.message ?: "unavailable"),
    )

    fun devices(): DeviceList = decode(get("/api/devices"))

    /** A read-only talk session; recreate it after changing the admitted account. */
    fun conversations(): ConversationClient {
        val capabilities = about().capabilities.toSet()
        val owner = !me().isGuest
        return ConversationClient(capabilities, owner, { path -> transport.exchange(path, headers, null) }) { path, body ->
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
        return DecisionReply(response.status, nodeError(response.body))
    }

    private fun me(): Me {
        val element = decode<JsonObject>(get("/api/me"))
        val isGuest = "guest" in element
        // Presence, including null or an unknown shape, removes owner-only data.
        val readable = if (isGuest) JsonObject(element - "rootChanges") else element
        val wire = decode<MeWire>(readable.toString())
        return Me(wire.account, wire.orgs, if (isGuest) emptyList() else wire.rootChanges.orEmpty(), isGuest)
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

    private fun isStaleToken(response: NodeResponse): Boolean = response.status == 403 &&
        runCatching { decode<ErrorBody>(response.body).error == "missing or wrong write token" }.getOrDefault(false)

    private fun accepted(response: NodeResponse): String {
        requireNode(response.status !in 300..399 && response.status !in setOf(401, 403), Failure.NOT_ADMITTED)
        requireNode(response.status in 200..299, Failure.REJECTED)
        return response.body
    }
}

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
