package agency.android.settings.history

import agency.android.client.node.Failure
import agency.android.client.organization.history.HistoryEntry
import agency.android.client.organization.history.HistoryPage
import agency.android.client.organization.history.HistoryRead
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import java.time.Instant
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The most versions of one org the screen holds: a page that would go past it is not taken, and the node's later ones are not drawn. */
internal const val MOST_VERSIONS_HELD = 2_000

/**
 * What the node says of the history of an org, for its owner: each version it keeps, oldest first, a page at a time. The org is chosen among the ones the owner can read. A later page is asked for
 * after the last version held, never from text; one that fails says so and can be asked again, and never reads as the end. Read only.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HistoryPane(
    first: List<HistoryPage>, orgNames: Map<String, String>, words: SettingsWords, readPage: (String, Long) -> HistoryRead,
    modifier: Modifier = Modifier, reads: CoroutineContext = Dispatchers.IO, now: () -> Instant = Instant::now, mostHeld: Int = MOST_VERSIONS_HELD,
    isEnded: Boolean = false, onSignInEnded: () -> Unit = {},
) {
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    val shown = first.firstOrNull { it.org == chosen } ?: first.firstOrNull() ?: return
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        if (first.size > 1) {
            Text(words.text("members.org"), style = MaterialTheme.typography.bodyMedium)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                first.forEach { one ->
                    FilterChip(selected = one.org == shown.org, onClick = { chosen = one.org }, modifier = Modifier.testTag("history-org-${one.org}"),
                        label = { Text(orgNames[one.org] ?: one.org) })
                }
            }
        }
        key(shown) { OrgHistory(shown, words, readPage, reads, now, mostHeld, isEnded, onSignInEnded) }
    }
}

@Composable
private fun OrgHistory(first: HistoryPage, words: SettingsWords, readPage: (String, Long) -> HistoryRead, reads: CoroutineContext, now: () -> Instant, mostHeld: Int,
    isEnded: Boolean, onSignInEnded: () -> Unit) {
    var entries by remember { mutableStateOf(first.entries) }
    var more by remember { mutableStateOf(first.more) }
    var isLoading by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun next() {
        val after = entries.lastOrNull()?.version ?: return
        isLoading = true
        scope.launch {
            val answer = withContext(reads) { readPage(first.org, after) }
            if (answer is HistoryRead.Failed && answer.reason == Failure.NOT_ADMITTED) onSignInEnded()
            val page = (answer as? HistoryRead.Ready)?.page?.takeIf { it.org == first.org }
            val taken = page?.entries.orEmpty()
            if (page != null && taken.isNotEmpty() && taken.first().version == after + 1 && entries.size + taken.size <= mostHeld) {
                entries = entries + taken
                more = page.more
                failed = false
            } else failed = true
            isLoading = false
        }
    }
    val at = now()
    if (entries.isEmpty()) Text(words.text("history.empty"), color = MaterialTheme.colorScheme.onSurfaceVariant)
    entries.forEach { VersionRow(it, words, at) }
    if (more) {
        if (failed) Text(words.text("failed.title"), color = MaterialTheme.colorScheme.error)
        if (!isEnded) OutlinedButton(onClick = ::next, enabled = !isLoading, modifier = Modifier.testTag("history-more")) {
            Text(words.text(if (isLoading) "history.loadingMore" else if (failed) "history.retry" else "history.more"))
        }
    }
}
