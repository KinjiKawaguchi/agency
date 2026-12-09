package agency.android.client.pairing

import agency.android.client.inbox.Me
import agency.android.client.node.*
import kotlinx.serialization.json.*

internal const val MOST_CHANGE_BYTES = 16 * 1024
private const val MOST_MESSAGE = 200

/**
 * Sends a signed device change for the owner. A guest is refused before the network; the body must be a JSON object of a bounded size (it is sent as it is, never re-encoded: its bytes are what was
 * signed); the path is the one `POST /api/devices/changes` and no other. The write token is read first and asked again once for the node's refusal of a stale one (`AccountWrite`). A change whose
 * answer did not come, or is none of the four outcomes, is [DeviceChangeResult.NotKnown], never a failure and never done: the change may have been written.
 */
internal class DeviceChangeClient(viewer: Me, channel: WriteChannel) : DeviceChanges {
    private val allowed = !viewer.isGuest
    private val write = AccountWrite(channel)

    override fun send(signedChange: String): DeviceChangeResult = try {
        requireNode(signedChange.length <= MOST_CHANGE_BYTES && signedChange.toByteArray(Charsets.UTF_8).size <= MOST_CHANGE_BYTES, Failure.INVALID_INPUT)
        requireNode(runCatching { Json.parseToJsonElement(signedChange) }.getOrNull() is JsonObject, Failure.INVALID_INPUT)
        if (!allowed) DeviceChangeResult.Refused(403, "") else {
            val response = write.send(HttpMethod.POST, CHANGES_PATH, signedChange)
            when (response.status) {
                in 300..399, 401 -> DeviceChangeResult.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> try { taken(response.body) } catch (_: NodeFailure) { DeviceChangeResult.NotKnown }
                429 -> DeviceChangeResult.Refused(429, "")
                in 400..499 -> DeviceChangeResult.Refused(response.status, refusalReason(response.body))
                else -> DeviceChangeResult.NotKnown
            }
        }
    } catch (failure: NodeFailure) { DeviceChangeResult.Failed(failure.reason) }

    /** The answer is one of the four outcomes, with the node's message only where it gives one and as a printable text. */
    private fun taken(body: String): DeviceChangeResult {
        val raw = decode<JsonObject>(body)
        val outcome = when (raw.text("outcome")) {
            "applied" -> DeviceChangeOutcome.APPLIED
            "delivered" -> DeviceChangeOutcome.DELIVERED
            "pending" -> DeviceChangeOutcome.PENDING
            "queued" -> DeviceChangeOutcome.QUEUED
            else -> throw NodeFailure(Failure.INVALID_RESPONSE)
        }
        return DeviceChangeResult.Taken(outcome, if (raw.present("message")) raw.label("message", MOST_MESSAGE) else null)
    }

    private companion object {
        const val CHANGES_PATH = "/api/devices/changes"
    }
}
