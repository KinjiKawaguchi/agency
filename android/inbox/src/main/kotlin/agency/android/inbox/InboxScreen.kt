package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.client.reading.Reading
import agency.android.client.reading.countOf
import agency.android.inbox.decision.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

data class InboxListState(
    val conditions: InboxConditions = InboxConditions(), val folded: Set<InboxGroup> = emptySet(),
    val seen: SeenReplies = SeenReplies(), val selected: String? = null,
) {
    fun open(entry: InboxEntry): InboxListState = copy(seen = seen.open(entry), selected = entry.key)

    /** The list with exactly these conditions, no group folded and nothing open. */
    fun showing(conditions: InboxConditions): InboxListState = copy(conditions = conditions, folded = emptySet(), selected = null)
}

/**
 * The header and conditions stay above the independently scrolling list. [asked] replaces the conditions once, and [onAskedShown]
 * says it was taken. [onRetry] is what a pull of the list, its screen reader action and the buttons of a failed read do.
 */
@Composable
fun InboxScreen(
    read: InboxReading, ui: InboxListState, onChange: (InboxListState) -> Unit,
    onRetry: () -> Unit, onOpen: (InboxEntry) -> Unit, modifier: Modifier = Modifier,
    showExcerpt: Boolean = LocalConfiguration.current.screenWidthDp >= 720,
    recent: RecentDecisionGroup? = null,
    /** What the org's names say for the held changes; none while they are being read (the node's own words stand). */
    heldNames: agency.android.client.held.HeldNames? = agency.android.client.held.HeldNames.NONE,
    asked: InboxConditions? = null, onAskedShown: () -> Unit = {},
    rereading: InboxRereading = InboxRereading(),
) {
    val language = LocalConfiguration.current.locales[0].language
    val words = remember(language) { InboxWords.forLanguage(language) }
    val snapshot = read.snapshotSoFar()
    val partialRead = read is Reading.Partial
    val decided = recent?.entries.orEmpty()
    val entries = remember(snapshot, words, decided, heldNames) { snapshot?.entries(words, heldNames)?.filterNot { entry ->
        entry.request?.let { decided.hides(RequestKey(entry.org, checkNotNull(entry.team), it.id), it) } == true
    } }
    // One change for both: each writes the whole state, so two of them after one drawing would lose the first.
    LaunchedEffect(snapshot, asked) {
        if (entries == null && asked == null) return@LaunchedEffect
        val received = if (entries == null) ui else ui.copy(seen = ui.seen.receive(entries))
        onChange(if (asked == null) received else received.showing(asked))
        if (asked != null) onAskedShown()
    }
    Column(modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(words.text("title"), fontSize = 26.sp,
            modifier = Modifier.semantics { heading() }.readsAgain(words.text("failed.retry"), onRetry))
        if (read is Reading.Loading || read is Reading.Complete) {
            InboxSummary(words, read.countOf { checkNotNull(entries).size }, snapshot?.waitingPeople)
        }
        InboxControls(snapshot, entries, ui.conditions, words, partialRead) { onChange(ui.copy(conditions = it)) }
        PullToReadAgain(rereading.isAsked, words.text("loading"), onRetry, Modifier.weight(1f)) {
            when (read) {
                Reading.Loading -> InboxSkeleton(words)
                is Reading.Unreadable -> UnreadInbox(words, rereading.failure, onRetry)
                is Reading.Partial, is Reading.Complete -> key(ui.conditions) {
                    InboxRows(checkNotNull(snapshot), checkNotNull(entries), ui, words, showExcerpt, partialRead, onChange, onRetry, recent,
                        rereading.failure) { entry -> onChange(ui.open(entry)); onOpen(entry) }
                }
            }
        }
    }
}

/** A first read that failed: the failure and its button alone, in a list so that it too can be pulled. */
@Composable
private fun UnreadInbox(words: InboxWords, failure: String?, onRetry: () -> Unit) {
    LazyColumn(Modifier.fillMaxSize()) {
        item {
            if (failure == null) InboxFailure(words, onRetry)
            else ReadFailureNotice(failure, words.text("failed.retry"), onRetry)
        }
    }
}

@Composable
private fun InboxRows(
    snapshot: InboxSnapshot, entries: List<InboxEntry>, ui: InboxListState, words: InboxWords, showExcerpt: Boolean,
    partialRead: Boolean,
    onChange: (InboxListState) -> Unit, onRetry: () -> Unit, recent: RecentDecisionGroup?, failure: String?, onOpen: (InboxEntry) -> Unit,
) {
    val decisions = recent?.entries.orEmpty().filter { it.matches(ui.conditions) }
    val groups = sections(entries, ui.conditions, ui.folded)
    val retry = words.text("failed.retry")
    LazyColumn(Modifier.fillMaxSize().testTag("inbox-list-scroll"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (failure != null) item(key = "read-failure") { ReadFailureNotice(failure, retry, onRetry) }
        snapshot.teams.filter { it.source.error != null || it.source.knownKind == SnapshotSourceKind.UNKNOWN }.forEach { team ->
            item(key = "source:${team.view.org}:${team.view.team}") { InboxSourceNotice(team.source, team.view.label, words, onRetry) }
        }
        if (!partialRead && groups.isEmpty() && decisions.isEmpty() && snapshot.refusedLater.isEmpty()) item(key = "empty") {
            InboxEmpty(words, ui.conditions.narrowed) { onChange(ui.copy(conditions = InboxConditions())) }
        }
        groups.forEach { group ->
            item(key = "group:${group.kind}") {
                TextButton(onClick = { onChange(ui.copy(folded = ui.folded.toggled(group.kind))) }, modifier = Modifier.fillMaxWidth().testTag("group:${group.kind}")) {
                    Text(if (group.folded) "›" else "⌄")
                    Text(words.text(group.kind.wordKey), modifier = Modifier.weight(1f).padding(start = 8.dp))
                    Text(group.count.toString())
                }
            }
            items(group.rows, key = { it.key }) { entry ->
                InboxCard(entry, ui, words, showExcerpt, snapshot.me.orgs.size > 1, Modifier.readsAgain(retry, onRetry), onOpen)
            }
        }
        if (recent != null) item(key = "recent") {
            RecentDecisions(decisions, snapshot.refusedLater, ui.conditions.needle.isNotEmpty(), words, recent.canRetry, recent.onRetry,
                recent.onDiscard, onRetry)
        }
    }
}

internal val InboxGroup.wordKey: String get() = when (this) {
    InboxGroup.REQUESTS -> "kinds.request"
    InboxGroup.SIGNATURES -> "kinds.sign"
}
