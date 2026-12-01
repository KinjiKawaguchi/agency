package agency.android.inbox.decision

import agency.android.client.text.shownText
import agency.android.client.text.trimNodeWhitespace
import java.time.Duration
import java.time.Instant

/** Only node-provided reader text belongs here; never an exception, response body or authentication detail. */
class DecisionReason private constructor(val text: String?, val status: Int?) {
    companion object {
        fun fromNode(text: String?, status: Int? = null): DecisionReason {
            require(status == null || status in 100..599)
            val bounded = text?.let(::trimNodeWhitespace)?.let { raw ->
                val end = raw.offsetByCodePoints(0, minOf(500, raw.codePointCount(0, raw.length)))
                trimNodeWhitespace(shownText(raw.substring(0, end))).takeIf(String::isNotEmpty)
            }
            return DecisionReason(bounded, status)
        }
    }
}

/** The host reports the result of sending the retained envelope, including its original signed `at`. */
sealed interface DecisionResult {
    data object Accepted : DecisionResult
    data class Retryable(val signedAt: Instant, val reason: DecisionReason? = null,
        val kind: RetryKind = RetryKind.SEND_AGAIN) : DecisionResult
    data class Refused(val reason: DecisionReason) : DecisionResult
    data class Unexpected(val status: Int? = null) : DecisionResult {
        init { require(status == null || status in 100..599) }
    }
    data object Expired : DecisionResult
}

enum class RetryKind { SEND_AGAIN, SIGN_IN }

internal const val SIGN_IN_AGAIN = "sign in again: this sign-in was made with a key the provider does not publish"

/** Classify a failed HTTP call. A successful call needs its decision result decoded by the host first. */
fun decisionHttpFailure(status: Int, reason: String?, signedAt: Instant): DecisionResult {
    if (status !in 100..599) return DecisionResult.Unexpected()
    val detail = DecisionReason.fromNode(reason, status)
    return when {
        status in 300..399 || (status == 401 && reason == SIGN_IN_AGAIN) ->
            DecisionResult.Retryable(signedAt, kind = RetryKind.SIGN_IN)
        status in listOf(408, 425, 429) || status >= 500 -> DecisionResult.Retryable(signedAt, detail)
        status in 400..499 -> DecisionResult.Refused(detail)
        else -> DecisionResult.Unexpected(status)
    }
}

internal const val DECISION_MAX_AGE_SECONDS = 7L * 24 * 60 * 60

// Match the node's whole-second comparison: exactly seven days remains valid.
internal fun decisionExpired(signedAt: Instant, now: Instant): Boolean =
    Duration.between(signedAt, now).seconds > DECISION_MAX_AGE_SECONDS

internal fun RecentDecision.withResult(result: DecisionResult, now: Instant): RecentDecision {
    if (result !is DecisionResult.Retryable) return copy(result = result)
    if ((signedAt != null && signedAt != result.signedAt) || Duration.between(now, result.signedAt).seconds > 300) {
        return copy(result = DecisionResult.Unexpected())
    }
    return copy(signedAt = result.signedAt,
        result = if (decisionExpired(result.signedAt, now)) DecisionResult.Expired else result)
}
