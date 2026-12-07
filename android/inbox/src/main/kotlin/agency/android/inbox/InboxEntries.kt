package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.client.inbox.explanation.*
import agency.android.client.text.*

/** A display copy; the request and its wire values remain untouched. */
data class InboxEntry(
    val key: String, val kind: InboxGroup, val org: String, val team: String?,
    val orgLabel: String, val teamLabel: String?, val title: String, val author: String?,
    val lastAt: String, val request: Request?, val waiting: Int, val change: RootChange? = null,
) {
    val posts: Int get() = request?.let { 1 + it.thread.orEmpty().size } ?: 0
    val firstLine: String get() = shownText(request?.context.orEmpty()).lineSequence().firstOrNull { it.isNotBlank() }.orEmpty()
    val explanationTexts: List<String> get() = request?.let { readExplanation(it.explanation, it.context)?.searchTexts() }.orEmpty()
    val searchable: List<String> get() = listOfNotNull(title, org, team, orgLabel, teamLabel, author) +
        request?.let { listOf(shownText(it.context), shownText(it.document.orEmpty())) +
            it.options.flatMap { option -> listOf(shownText(option.text), shownText(option.detail.orEmpty())) } +
            it.thread.orEmpty().map { post -> shownText(post.text) } }.orEmpty() + explanationTexts
}

fun InboxSnapshot.entries(words: InboxWords = InboxWords.forLanguage("en")): List<InboxEntry> {
    val requests = requests.map { item ->
        val team = teams.single { it.view.org == item.key.org && it.view.team == item.key.team }.view
        val request = item.request
        InboxEntry("request:${item.key.org}:${item.key.team}:${item.key.request}", item.group,
            item.key.org, item.key.team, shownLabel(item.orgLabel), shownLabel(item.teamLabel),
            shownLabel(request.title), shownLabel(team.people.firstOrNull { it.id == request.from }?.label ?: request.from),
            request.thread.orEmpty().lastOrNull()?.at ?: request.createdAt, request,
            team.people.count { it.id in request.blocks })
    }
    val signs = me.rootChanges.map { change ->
        InboxEntry("sign:${change.org}:${change.id}", InboxGroup.SIGNATURES, change.org, null,
            shownLabel(me.orgs.firstOrNull { it.id == change.org }?.label ?: change.org), null,
            describeChange(change, words), null, change.receivedAt, null, 0, change)
    }
    return requests + signs
}

private fun describeChange(change: RootChange, words: InboxWords): String {
    val member = change.member
    val label = change.label
    val device = change.device
    val values = when {
        change.kind in setOf("addMember", "addDevice") && member != null && label != null ->
            arrayOf("label" to shownLabel(label), "member" to shownLabel(member))
        change.kind == "removeDevice" && member != null && device != null ->
            arrayOf("device" to shownLabel(device), "member" to shownLabel(member))
        change.kind == "renameDevice" && member != null && device != null && label != null ->
            arrayOf("device" to shownLabel(device), "label" to shownLabel(label), "member" to shownLabel(member))
        else -> return shownLabel(change.what)
    }
    return words.text("root.${change.kind}", *values)
}

/** Opening a request acknowledges team replies; a first sight establishes the baseline. */
data class SeenReplies(val counts: Map<String, Int> = emptyMap()) {
    fun receive(entries: List<InboxEntry>): SeenReplies = copy(counts = counts + entries.filter { it.key !in counts }
        .associate { it.key to it.request?.thread.orEmpty().size })
    fun open(entry: InboxEntry): SeenReplies = copy(counts = counts + (entry.key to entry.request?.thread.orEmpty().size))
    fun unread(entry: InboxEntry): Int = counts[entry.key]?.let { read ->
        entry.request?.thread.orEmpty().drop(read).count { it.by == null }
    } ?: 0
}
