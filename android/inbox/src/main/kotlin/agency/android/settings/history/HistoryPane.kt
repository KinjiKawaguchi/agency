package agency.android.settings.history

import agency.android.client.organization.history.HistoryPage
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import java.time.Instant

/**
 * What the node says of the history of an org, for its owner: each version it keeps, newest first, read whole before it is drawn (`readWholeHistory`). The org is chosen among the ones the owner can
 * read. Read only.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HistoryPane(histories: List<HistoryPage>, orgNames: Map<String, String>, words: SettingsWords, modifier: Modifier = Modifier, now: () -> Instant = Instant::now) {
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    val shown = histories.firstOrNull { it.org == chosen } ?: histories.firstOrNull() ?: return
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        if (histories.size > 1) {
            Text(words.text("members.org"), style = MaterialTheme.typography.bodyMedium)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                histories.forEach { one ->
                    FilterChip(selected = one.org == shown.org, onClick = { chosen = one.org }, modifier = Modifier.testTag("history-org-${one.org}"),
                        label = { Text(orgNames[one.org] ?: one.org) })
                }
            }
        }
        val at = now()
        if (shown.entries.isEmpty()) Text(words.text("history.empty"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        shown.entries.asReversed().forEach { VersionRow(it, words, at) }
    }
}
