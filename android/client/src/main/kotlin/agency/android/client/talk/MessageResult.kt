package agency.android.client.talk

import agency.android.client.node.NodeResponse
import agency.android.client.node.nodeError

private const val SIGN_IN_AGAIN = "sign in again: this sign-in was made with a key the provider does not publish"

/** A successful HTTP response is authoritative even when its outcome is new or unreadable. */
internal fun messageResult(response: NodeResponse): MessageSendResult {
    val status = response.status
    return when {
        status !in 100..599 -> MessageSendResult.Unexpected()
        status in 200..299 -> MessageSendResult.Accepted
        status in 300..399 || (status == 401 && nodeError(response.body) == SIGN_IN_AGAIN) -> MessageSendResult.SignInRequired
        status in setOf(408, 425, 429) || status >= 500 -> MessageSendResult.Retryable(
            response.retryAfterSeconds?.takeIf { it >= 0 }?.coerceAtMost(3600))
        status in 400..499 -> MessageSendResult.Refused(status)
        else -> MessageSendResult.Unexpected(status)
    }
}
