package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.client.text.*
import androidx.compose.foundation.BorderStroke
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
}

/** The header and conditions stay above the independently scrolling list. */
@Composable
fun InboxScreen(
    read: InboxRead, ui: InboxListState, onChange: (InboxListState) -> Unit,
    onRetry: () -> Unit, onOpen: (InboxEntry) -> Unit, modifier: Modifier = Modifier,
) {
    val language = LocalConfiguration.current.locales[0].language
    val words = remember(language) { InboxWords.forLanguage(language) }
    val snapshot = (read as? InboxRead.Ready)?.snapshot
    val entries = remember(snapshot, words) { snapshot?.entries(words) }
    LaunchedEffect(snapshot) {
        if (entries != null) onChange(ui.copy(seen = ui.seen.receive(entries)))
    }
    Column(modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(words.text("title"), fontSize = 26.sp, modifier = Modifier.semantics { heading() })
        if (read !is InboxRead.Failed) InboxSummary(words, entries?.size, snapshot?.waitingPeople)
        InboxControls(snapshot, entries, ui.conditions, words) { onChange(ui.copy(conditions = it)) }
        when (read) {
            InboxRead.Loading -> InboxSkeleton(words)
            is InboxRead.Failed -> InboxFailure(words, onRetry)
            is InboxRead.Ready -> key(ui.conditions) {
                InboxRows(read.snapshot, checkNotNull(entries), ui, words, onChange, onRetry) { entry ->
                    onChange(ui.open(entry)); onOpen(entry)
                }
            }
        }
    }
}

@Composable
private fun InboxRows(
    snapshot: InboxSnapshot, entries: List<InboxEntry>, ui: InboxListState, words: InboxWords,
    onChange: (InboxListState) -> Unit, onRetry: () -> Unit, onOpen: (InboxEntry) -> Unit,
) {
    val groups = sections(entries, ui.conditions, ui.folded)
    val wide = LocalConfiguration.current.screenWidthDp >= 720
    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        snapshot.teams.filter { it.source.error != null || it.source.knownKind == SnapshotSourceKind.UNKNOWN }.forEach { team ->
            item(key = "source:${team.view.org}:${team.view.team}") { ReplicaNotice(team, words, onRetry) }
        }
        if (groups.isEmpty()) item(key = "empty") {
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
                InboxCard(entry, ui, words, wide, snapshot.me.orgs.size > 1, onOpen)
            }
        }
    }
}

internal val InboxGroup.wordKey: String get() = when (this) {
    InboxGroup.DECISIONS -> "kinds.decision"
    InboxGroup.QUESTIONS -> "kinds.question"
    InboxGroup.SIGNATURES -> "kinds.sign"
}

@Composable
private fun ReplicaNotice(team: TeamSnapshot, words: InboxWords, onRetry: () -> Unit) {
    val source = team.source
    val error = source.error
    val fetchedAt = source.fetchedAt
    val message = if (error == null) words.text("failed.title") else if (fetchedAt == null)
        words.text("replica.neverRead", "reason" to shownText(error)) else
        words.text("replica.staleCopy", "when" to shownLabel(fetchedAt), "reason" to shownText(error))
    OutlinedCard(border = BorderStroke(1.dp, MaterialTheme.colorScheme.error)) {
        Column(Modifier.padding(12.dp)) {
            Text(shownLabel(team.view.label), style = MaterialTheme.typography.labelLarge)
            Text(message, style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = onRetry) { Text(words.text("failed.retry")) }
        }
    }
}
