package agency.android.inbox

import agency.android.client.inbox.InboxGroup
import agency.android.client.text.*

enum class InboxOrder { RECENT, WAITING }

data class InboxConditions(
    val query: String = "", val places: Set<String> = emptySet(), val authors: Set<String> = emptySet(),
    val kind: InboxGroup? = null, val order: InboxOrder = InboxOrder.RECENT,
) {
    val needle: String get() = query.trim()
    val narrowed: Boolean get() = needle.isNotEmpty() || places.isNotEmpty() || authors.isNotEmpty() || kind != null
    fun matches(entry: InboxEntry): Boolean = (kind == null || kind == entry.kind) &&
        (places.isEmpty() || entry.org in places || (entry.team != null && "${entry.org}/${entry.team}" in places)) &&
        (authors.isEmpty() || entry.author in authors) &&
        (needle.isEmpty() || entry.searchable.any { it.contains(needle, ignoreCase = true) })
}

data class InboxSection(val kind: InboxGroup, val count: Int, val folded: Boolean, val rows: List<InboxEntry>)

fun sections(entries: List<InboxEntry>, conditions: InboxConditions, folded: Set<InboxGroup>): List<InboxSection> {
    val order = if (conditions.order == InboxOrder.WAITING) compareByDescending<InboxEntry> { it.waiting }
        .thenByDescending { inboxInstant(it.lastAt) } else compareByDescending { inboxInstant(it.lastAt) }
    val visible = entries.filter(conditions::matches).sortedWith(order)
    return InboxGroup.entries.mapNotNull { kind ->
        val rows = visible.filter { it.kind == kind }
        val closed = kind in folded && conditions.needle.isEmpty()
        if (rows.isEmpty()) null else InboxSection(kind, rows.size, closed, if (closed) emptyList() else rows)
    }
}

fun <T> Set<T>.toggled(value: T): Set<T> = if (value in this) this - value else this + value

fun matchRanges(text: String, query: String): List<IntRange> = query.trim().takeIf { it.isNotEmpty() }?.let {
    Regex(Regex.escape(it), RegexOption.IGNORE_CASE).findAll(text).map { hit -> hit.range }.toList()
}.orEmpty()

data class SearchHit(val label: String, val text: String)

/** A hit in a post stays visible on the card even when its title does not match. */
fun searchHit(entry: InboxEntry, query: String, words: InboxWords): SearchHit? {
    val needle = query.trim()
    val request = entry.request ?: return null
    if (needle.isEmpty() || entry.title.contains(needle, ignoreCase = true)) return null
    val sources = request.thread.orEmpty().asReversed().map { words.text("card.hit", "who" to shownLabel(it.from)) to shownText(it.text) } +
        listOf(words.text("card.hitFirst") to shownText(request.context), words.text("card.hitDocument") to shownText(request.document.orEmpty())) +
        request.options.map { words.text("card.hitOption") to shownText(it.text + " " + it.detail.orEmpty()) } +
        entry.explanationTexts.map { words.text("card.hitFirst") to it }
    return sources.firstNotNullOfOrNull { (label, text) ->
        val flat = text.replace(Regex("\\s+"), " ")
        val at = flat.indexOf(needle, ignoreCase = true)
        if (at < 0) null else {
            val start = (at - 14).coerceAtLeast(0)
            val end = (start + maxOf(56, needle.length + 14)).coerceAtMost(flat.length)
            SearchHit(label, (if (start > 0) "…" else "") + flat.substring(start, end) + if (end < flat.length) "…" else "")
        }
    }
}
