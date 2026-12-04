package agency.android.app.talk.outbox

import agency.android.client.talk.MessageSendResult
import java.time.Instant
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The store has already verified the signed body with the native protocol implementation. */
internal fun KeptMessage.deadline(): Long {
    val body = messageStoreJson.parseToJsonElement(document).jsonObject.getValue("body").jsonObject
    return Instant.parse(body.getValue("at").jsonPrimitive.content).toEpochMilli() + 3_600_000
}

internal fun KeptMessage.after(result: MessageSendResult, now: Long): KeptMessage? {
    val tried = if (attempts == Int.MAX_VALUE) attempts else attempts + 1
    return when (result) {
        MessageSendResult.Accepted -> null
        MessageSendResult.SignInRequired -> copy(phase = MessagePhase.SIGN_IN, nextAtEpochMillis = null, status = null)
        is MessageSendResult.Refused -> copy(phase = MessagePhase.REFUSED, attempts = tried,
            nextAtEpochMillis = null, status = result.status)
        is MessageSendResult.Unexpected -> copy(phase = MessagePhase.UNEXPECTED, attempts = tried,
            nextAtEpochMillis = null, status = result.status)
        is MessageSendResult.Retryable -> if (deadline() <= now)
            copy(phase = MessagePhase.STOPPED, attempts = tried, nextAtEpochMillis = null, status = null)
        else copy(phase = MessagePhase.QUEUED, attempts = tried, status = null,
            nextAtEpochMillis = now + maxOf(messageBackoff(tried),
                (result.retryAfterSeconds ?: 0).coerceIn(0, 3600) * 1000))
    }
}

private fun messageBackoff(attempts: Int): Long = when (attempts) {
    1 -> 5_000
    2 -> 15_000
    3 -> 60_000
    else -> 300_000
}
