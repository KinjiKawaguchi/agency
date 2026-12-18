package agency.android.organization.goal.numbers

import agency.android.client.organization.outcomes.*
import agency.android.organization.budget.Muted
import agency.android.organization.outcomes.OutcomeUi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import kotlinx.coroutines.withContext

/**
 * Every number entered for a KPI, newest first, each with its day; one that a later entry for its day replaced is marked, not hidden. Read once it is unfolded, and again each time an
 * entry of this page may have gone out. A node that refuses the history, as it does anyone but the owner, shows nothing.
 */
@Composable
internal fun NumberHistory(controls: NumberControls, kpi: OutcomeKpi, ui: OutcomeUi) {
    var attempt by remember(controls, kpi.id) { mutableIntStateOf(0) }
    var read by remember(controls, kpi.id) { mutableStateOf<NumberHistoryRead?>(null) }
    val changes = controls.actions.changes
    LaunchedEffect(controls, kpi.id, attempt, changes) { read = withContext(controls.reads) { controls.numbers.history(controls.org, kpi.id) } }
    HistoryContent(read, kpi, ui) { attempt++ }
}

/** The history as it stands: bars while it is read, nothing when the node refuses it, a failure with its retry, and the entries. */
@Composable
internal fun HistoryContent(read: NumberHistoryRead?, kpi: OutcomeKpi, ui: OutcomeUi, onRetry: () -> Unit) {
    Column(Modifier.fillMaxWidth().testTag("history-${kpi.id}"), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(ui.words.text("outcomes.history.title"), style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
        when (read) {
            null -> HistoryLoading()
            NumberHistoryRead.Denied -> Unit
            is NumberHistoryRead.Failed -> Column(Modifier.testTag("history-failed-${kpi.id}")) {
                Text(ui.words.text("readFailed"))
                TextButton(onRetry, Modifier.testTag("history-retry-${kpi.id}")) { Text(ui.words.text("retry")) }
            }
            is NumberHistoryRead.Ready -> if (read.entries.isEmpty()) Muted(ui.words.text("outcomes.history.empty"), Modifier.testTag("history-empty-${kpi.id}"))
                else HistoryList(read.entries, kpi, ui)
        }
    }
}

@Composable
private fun HistoryList(entries: List<NumberEntry>, kpi: OutcomeKpi, ui: OutcomeUi) {
    val replaced = remember(entries) { replacedIn(entries) }
    entries.forEachIndexed { index, entry ->
        HorizontalDivider()
        val line = "${ui.format.day(LocalDate.parse(entry.date))}  ${ui.format.value(kpi, entry.value)}"
        Column(Modifier.fillMaxWidth().padding(vertical = 6.dp).testTag("history-entry-${kpi.id}-$index")) {
            if (replaced[index]) {
                Text(line, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                Muted(ui.words.text("outcomes.history.replaced"), Modifier.testTag("history-replaced-${kpi.id}-$index"))
            } else Text(line, style = MaterialTheme.typography.bodyMedium)
        }
    }
}

/** Places for what the node has not answered yet, with no number in them. */
@Composable
private fun HistoryLoading() = Column(Modifier.testTag("history-loading"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    listOf(0.4f, 0.5f, 0.45f).forEach { Box(Modifier.fillMaxWidth(it).height(14.dp).background(MaterialTheme.colorScheme.surfaceVariant, MaterialTheme.shapes.extraSmall)) }
}
