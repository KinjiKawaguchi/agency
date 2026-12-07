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
    /** `retryAfterSeconds`: the wait the node asked for (`Retry-After`), at most an hour of it counted ([retryWait]). */
    data class Retryable(val signedAt: Instant, val reason: DecisionReason? = null,
        val kind: RetryKind = RetryKind.SEND_AGAIN, val retryAfterSeconds: Long? = null) : DecisionResult
    data class Refused(val reason: DecisionReason) : DecisionResult
    data class Unexpected(val status: Int? = null) : DecisionResult {
        init { require(status == null || status in 100..599) }
    }
    data object Expired : DecisionResult
}

enum class RetryKind { SEND_AGAIN, SIGN_IN }

internal const val SIGN_IN_AGAIN = "sign in again: this sign-in was made with a key the provider does not publish"

/** Classify a failed HTTP call. A successful call needs its decision result decoded by the host first. */
fun decisionHttpFailure(status: Int, reason: String?, signedAt: Instant, retryAfterSeconds: Long? = null): DecisionResult {
    if (status !in 100..599) return DecisionResult.Unexpected()
    val detail = DecisionReason.fromNode(reason, status)
    return when {
        status in 300..399 || (status == 401 && reason == SIGN_IN_AGAIN) ->
            DecisionResult.Retryable(signedAt, kind = RetryKind.SIGN_IN)
        status in listOf(408, 425, 429) || status >= 500 -> DecisionResult.Retryable(signedAt, detail, retryAfterSeconds = retryAfterSeconds)
        status in 400..499 -> DecisionResult.Refused(detail)
        else -> DecisionResult.Unexpected(status)
    }
}

/** The waits before the second, third, fourth and fifth try, and every later one: the web's and the iPhone's (5 s, 15 s, 1 min, 5 min). */
internal val RETRY_WAITS: List<Duration> = listOf(5L, 15L, 60L, 300L).map(Duration::ofSeconds)

/** The longest `Retry-After` that is waited out: a node that asks for more is tried again after an hour. */
internal val LONGEST_RETRY_AFTER: Duration = Duration.ofHours(1)

/** How long a decision whose try number [tries] did not reach the node waits before the next: its step of [RETRY_WAITS], or what the node asked for when that is longer. */
fun retryWait(tries: Int, retryAfterSeconds: Long?): Duration {
    val step = RETRY_WAITS[(tries.coerceAtLeast(1) - 1).coerceAtMost(RETRY_WAITS.size - 1)]
    val asked = retryAfterSeconds?.let { Duration.ofSeconds(it.coerceAtLeast(0)).coerceAtMost(LONGEST_RETRY_AFTER) }
    return if (asked != null && asked > step) asked else step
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
    if (decisionExpired(result.signedAt, now)) return copy(signedAt = result.signedAt, result = DecisionResult.Expired)
    // A decision that did not reach the node is sent again by itself; one that waits for the sign-in has no time of its own.
    val next = if (result.kind == RetryKind.SEND_AGAIN) now + retryWait(tries, result.retryAfterSeconds) else null
    return copy(signedAt = result.signedAt, result = result, nextTryAt = next)
}
