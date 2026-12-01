package agency.android.inbox.item

import agency.android.client.text.shownLabel
import agency.android.inbox.InboxWords

/** One interpretation of the current draft for the inline box, bar and modal. */
internal class ItemActions(item: RequestItem, draft: ItemDraft, words: InboxWords) {
    val primary = item.response(draft)
    val comment = item.response(draft, commentOnly = true)
    val hasComment = item.request.kind != "question" && item.request.options.isNotEmpty()
    private val picked = item.request.options.firstOrNull { it.key == draft.choice }
    private val verb = if (item.request.kind == "question") "reply" else "decide"
    val primaryLabel = picked?.let { words.text("box.${verb}With", "option" to shownLabel(it.text)) } ?: words.text("box.$verb")
    val openLabel = if (hasComment) words.text("bar.decideOrComment") else words.text("box.$verb")
    val needsOption = hasComment && picked == null
}
