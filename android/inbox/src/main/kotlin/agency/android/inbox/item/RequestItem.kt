package agency.android.inbox.item

import agency.android.client.inbox.*
import agency.android.client.inbox.places.Place
import agency.android.client.inbox.places.placedOf
import agency.android.client.inbox.places.sentTextOf
import agency.android.client.text.*
import agency.android.inbox.InboxWords

/** The node's request and addressing data, before any display substitutions. */
data class RequestItem(
    val key: RequestKey, val request: Request, val orgLabel: String, val teamLabel: String,
    val people: List<Person>, val viewer: String?, val accountId: String, val isMine: Boolean, val source: SnapshotSource,
    /** The home node holds a decision on it that the team has not applied: one opened before that is not decided again. */
    val isDecided: Boolean = false,
) {
    val author: String get() = name(request.from)
    val waiting: Int get() = people.count { it.id in request.blocks }
    val canAnswer: Boolean get() = isMine && !isDecided && request.isOwnerTurn && request.isKnownKind &&
        request.answerWith.kind in setOf("answer", "judge") && validDecisionTarget(request.answerWith.target)
    fun name(id: String): String = shownLabel(people.firstOrNull { it.id == id }?.label ?: id)
}

fun InboxSnapshot.requestItem(key: RequestKey): RequestItem? {
    val team = teams.firstOrNull { it.view.org == key.org && it.view.team == key.team } ?: return null
    val request = team.view.requests.firstOrNull { it.id == key.request } ?: return null
    val org = me.orgs.firstOrNull { it.id == key.org } ?: return null
    return RequestItem(key, request, org.label, team.view.label, team.view.people, team.viewer, me.account.id, request.id in team.mine, team.source,
        queued.any { it.decides(key.org, key.team, request) })
}

/**
 * Drafts are keyed so moving to another request cannot carry a choice or comment with it. A draft about a place of the request's page sends the place's line first in its text
 * (docs/protocol.md, "Comments"), so what is signed, shown back and counted is [commentText].
 */
data class ItemDraft(val key: RequestKey, val choice: String? = null, val text: String = "", val place: Place? = null) {
    val commentText: String get() = sentTextOf(text, place)
    val charactersOver: Int get() = commentText.let { (it.codePointCount(0, it.length) - MAX_DECISION_TEXT).coerceAtLeast(0) }
    fun forItem(item: RequestItem): ItemDraft = if (key == item.key) this else ItemDraft(item.key)
    /**
     * This draft, sent and now given back, with what was written on its request [since]: its words go in front of the newer ones, the option picked since
     * stays, and a place is kept only where it is true of all the words.
     */
    fun givenBack(since: ItemDraft?): ItemDraft {
        if (since == null) return this
        val picked = since.choice ?: choice
        if (since.text.isBlank()) return copy(choice = picked, place = since.place ?: place)
        if (text.isBlank()) return since.copy(choice = picked)
        return ItemDraft(key, picked, "$text\n\n${since.text}", place.takeIf { it == since.place })
    }
    /** The draft after the option [optionKey] is pressed: that option chosen, or nothing chosen when it was the chosen one. */
    fun afterPress(optionKey: String): ItemDraft = copy(choice = if (choice == optionKey) null else optionKey)
}

/** An action for the host to confirm; this screen neither signs nor sends it. */
data class ItemResponse(val key: RequestKey, val answerWith: AnswerWith, val choice: String?, val text: String)

fun RequestItem.response(draft: ItemDraft, commentOnly: Boolean = false): ItemResponse? {
    if (!canAnswer || draft.key != key || draft.charactersOver > 0) return null
    val choice = request.options.firstOrNull { it.key == draft.choice }
    val hasText = draft.commentText.isNotEmpty()
    val ready = when {
        commentOnly -> request.kind != "question" && request.options.isNotEmpty() && hasText
        request.kind == "question" -> choice != null || hasText
        request.options.isNotEmpty() -> choice != null
        else -> hasText
    }
    if (!ready) return null
    return ItemResponse(key, request.answerWith, if (commentOnly) null else choice?.key, draft.commentText)
}

/** A post as the thread draws it: [text] is its words without the line of the place it is about, and [place] that place as the line names it. */
internal data class FeedPost(val id: Int, val author: String, val at: String, val text: String, val choice: String? = null, val place: Place? = null)

internal class PostFeed(item: RequestItem, expanded: Boolean, words: InboxWords) {
    val first = FeedPost(0, item.author, item.request.createdAt, shownText(item.request.context))
    private val replies = item.request.thread.orEmpty().mapIndexed { index, post ->
        val own = post.by == item.accountId
        val author = if (own) words.text("thread.you") else item.name(post.from)
        val choice = post.choice?.let { key -> item.request.options.firstOrNull { it.key == key }?.text ?: key }
        val placed = placedOf(post.text)
        FeedPost(index + 1, author, post.at, shownText(placed.body), choice?.let(::shownLabel), placed.place?.let { it.copy(heading = shownLabel(it.heading)) })
    }.asReversed()
    /** Every reply, newest first, folded or not: the comments on the page's places list them all. */
    val all: List<FeedPost> = replies
    val shown = if (expanded) replies else replies.take(6)
    val hidden = replies.size - shown.size
    val hasOlder = replies.size > 6
}
