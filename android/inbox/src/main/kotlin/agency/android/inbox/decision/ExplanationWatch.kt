package agency.android.inbox.decision

import agency.android.inbox.item.RequestItem
import kotlinx.serialization.json.JsonElement

/** Raw optional explanations remain significant even when the reader falls back to plain context. */
data class ExplanationStamp(val rich: JsonElement?, val context: String, val document: String?)
data class ExplanationWatch(val seen: ExplanationStamp, val forceConfirmation: Boolean = false) {
    fun held(item: RequestItem): Boolean = seen != item.explanationStamp()
    fun acknowledge(item: RequestItem): ExplanationWatch =
        if (held(item)) ExplanationWatch(item.explanationStamp(), true) else this
}

internal fun RequestItem.explanationStamp() = ExplanationStamp(request.explanation, request.context, request.document)

/** Replies and freshness metadata do not change what the confirmation says. */
internal fun RequestItem.sameDecisionBasis(other: RequestItem): Boolean =
    key == other.key && accountId == other.accountId && request.title == other.request.title &&
        request.kind == other.request.kind && request.answerWith == other.request.answerWith &&
        request.options == other.request.options && explanationStamp() == other.explanationStamp()
