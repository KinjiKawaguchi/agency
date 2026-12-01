package agency.android.client.node

import agency.android.client.inbox.*
import agency.android.client.pairing.*
import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*

/** Client API only. Admission and the hardware key's custody check belong to the platform adapter. */
class NodeClient internal constructor(private val transport: NodeTransport, private val release: AppRelease) {
    constructor(address: NodeAddress, release: AppRelease) : this(HttpNodeTransport(address), release)

    private val headers = mapOf("x-agency-client" to release.header, "x-agency-client-api" to "1")

    fun about(): About = decode<About>(get("/api/about")).also { it.check(release) }

    fun inbox(): InboxSnapshot {
        val richRequests = "richRequests" in about().capabilities
        val me = me()
        val teams = me.orgs.flatMap { org -> org.teams.map { team ->
            decode<TeamSnapshot>(get("/api/orgs/${pathId(org.id)}/teams/${pathId(team.id)}/view"))
                .also { requireNode(it.view.org == org.id && it.view.team == team.id) }
                .let { snapshot -> if (richRequests) snapshot else snapshot.copy(view = snapshot.view.copy(
                    requests = snapshot.view.requests.map { it.copy(explanation = null) })) }
        } }
        return InboxSnapshot(me, teams)
    }

    fun devices(): DeviceList = decode(get("/api/devices"))

    /** Call only with the identity of a platform key whose hardware custody was checked. */
    fun requestHardwareDevice(label: String, identity: PairingIdentity): DeviceRequest {
        val checkedLabel = deviceLabel(label)
        requireNode("deviceCustody" in about().capabilities, Failure.CUSTODY_UNSUPPORTED)
        val body = wireJson.encodeToString(DeviceRequestInput(checkedLabel, identity.publicKey, "hardware"))
        val first = writeDeviceRequest(body)
        val response = if (isStaleToken(first)) writeDeviceRequest(body) else first
        val request = decode<DeviceRequest>(accepted(response))
        request.check(identity)
        requireNode(request.custody == "hardware", Failure.PAIRING_MISMATCH)
        return request
    }

    private fun me(): Me {
        val element = decode<JsonObject>(get("/api/me"))
        val isGuest = "guest" in element
        // Presence, including null or an unknown shape, removes owner-only data.
        val readable = if (isGuest) JsonObject(element - "rootChanges") else element
        val wire = decode<MeWire>(readable.toString())
        return Me(wire.account, wire.orgs, if (isGuest) emptyList() else wire.rootChanges.orEmpty(), isGuest)
    }

    private fun writeDeviceRequest(body: String): NodeResponse {
        val session = decode<Session>(get("/api/session"))
        requireNode(session.writeToken.isNotEmpty() && session.writeToken.length <= 4096 &&
            session.writeToken.all { it in '!'..'~' })
        return transport.exchange("/api/devices/requests", headers + ("x-agency-token" to session.writeToken), body)
    }

    private fun get(path: String): String = accepted(transport.exchange(path, headers, null))

    private fun isStaleToken(response: NodeResponse): Boolean = response.status == 403 &&
        runCatching { decode<ErrorBody>(response.body).error == "missing or wrong write token" }.getOrDefault(false)

    private fun accepted(response: NodeResponse): String {
        requireNode(response.status !in setOf(401, 403), Failure.NOT_ADMITTED)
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

@Serializable private data class Session(val writeToken: String)
@Serializable private data class ErrorBody(val error: String)
