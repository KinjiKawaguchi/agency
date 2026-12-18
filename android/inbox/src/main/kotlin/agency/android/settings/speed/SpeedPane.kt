package agency.android.settings.speed

import agency.android.client.metrics.METRICS_PERIODS
import agency.android.client.metrics.Metrics
import agency.android.client.metrics.MetricsRead
import agency.android.client.metrics.SeriesKind
import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsWords
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.text.NumberFormat

/**
 * The node's own response times, for the owner: what a time means, the period to look at, and then what the node measured: the in-node reads against the node's budget, the objectives its operator
 * set, and the routes by group. Nothing is drawn until the node has answered; a node that does not measure says so in one line, and one that refuses the viewer leaves nothing (the row is not offered).
 * Another period draws a bar where the numbers were, since numbers of the first period must not stand under the second one's button.
 */
@Composable
fun SpeedPane(state: SpeedState, words: SettingsWords, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(words.text("speed.bounds"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Periods(state, words)
        when (val reading = state.reading) {
            Reading.Loading -> Box(Modifier.testTag("speed-loading").fillMaxWidth().height(96.dp).background(MaterialTheme.colorScheme.onSurface.copy(alpha = .12f), RoundedCornerShape(8.dp)))
            is Reading.Complete -> when (val read = reading.value) {
                is MetricsRead.Ready -> Report(read.metrics, words)
                MetricsRead.Unmeasured -> Text(words.text("speed.unavailable"), Modifier.testTag("speed-unavailable"), style = MaterialTheme.typography.bodyMedium)
                MetricsRead.Denied -> Unit
            }
            is Reading.Partial, is Reading.Unreadable -> SettingsReadFailed(words, state.retry)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Periods(state: SpeedState, words: SettingsWords) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        METRICS_PERIODS.forEach { days ->
            FilterChip(selected = days == state.days, onClick = { state.choose(days) }, label = { Text(periodText(days, words)) }, modifier = Modifier.testTag("speed-period-$days"))
        }
    }
}

@Composable
private fun Report(metrics: Metrics, words: SettingsWords) {
    val locale = LocalConfiguration.current.locales[0]
    val groups = groupsOf(metrics.series, SeriesKind.SERVE)
    if (groups.isEmpty() && metrics.series.none { it.count > 0 }) {
        Text(words.text("speed.none"), Modifier.testTag("speed-none"), style = MaterialTheme.typography.bodyMedium)
        return
    }
    metrics.budgetInNodeReadP95Ms?.let { Budget(metrics, it, words, locale) }
    if (metrics.objectives.isNotEmpty()) Objectives(metrics, words, locale)
    Groups(groups, words, locale)
}

@Composable
private fun Budget(metrics: Metrics, budgetMs: Double, words: SettingsWords, locale: java.util.Locale) {
    val reads = inNodeReads(metrics.series)
    Section("speed-budget", words.text("speed.budget.title")) {
        Text(words.text("speed.budget.lead", "bound" to durationText(budgetMs, words, locale)), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(budgetVerdictText(reads, budgetMs, words, locale), Modifier.testTag("speed-verdict"), style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Bold)
        reads?.let { Text(words.text("speed.budget.requests", "count" to NumberFormat.getIntegerInstance(locale).format(it.count)), style = MaterialTheme.typography.bodySmall) }
        val over = readsOverBudget(metrics.series, budgetMs)
        if (over.isNotEmpty()) {
            Text(words.text("speed.budget.overRoutes"), Modifier.testTag("speed-over-title"), style = MaterialTheme.typography.labelLarge)
            over.forEach { row -> Text(row.key + (row.p95?.let { "  " + boundText(it, words, locale) } ?: ""), Modifier.testTag("speed-over"), style = MaterialTheme.typography.bodySmall) }
        }
    }
}

@Composable
private fun Objectives(metrics: Metrics, words: SettingsWords, locale: java.util.Locale) =
    Section("speed-objectives", words.text("speed.objectives.title")) {
        Text(words.text("speed.objectives.lead"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        metrics.objectives.forEach { objective ->
            val line = objectiveLine(objective, words, locale)
            Column(Modifier.fillMaxWidth().testTag("speed-objective"), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(line.target, style = MaterialTheme.typography.bodyMedium)
                Text(line.state, fontWeight = FontWeight.Bold, style = MaterialTheme.typography.bodyMedium)
                line.measured?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            }
        }
    }

@Composable
private fun Groups(groups: List<GroupRow>, words: SettingsWords, locale: java.util.Locale) {
    if (groups.isEmpty()) return
    val integers = NumberFormat.getIntegerInstance(locale)
    Section("speed-groups", words.text("speed.groups.title")) {
        groups.forEachIndexed { index, group ->
            if (index > 0) HorizontalDivider()
            Column(Modifier.fillMaxWidth().testTag("speed-group-${group.row.key}"), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(groupName(group.row.key, words), style = MaterialTheme.typography.bodyLarge)
                Text("${words.text("speed.groups.requests")} ${integers.format(group.row.count)} / ${words.text("speed.groups.errors")} ${integers.format(group.row.errors)}", style = MaterialTheme.typography.bodySmall)
                Text(percentilesText(group.row, words, locale), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

/** `p50 5 ミリ秒 以下 / p95 … / p99 …`: the percentiles a row has, each as the bucket it falls in. */
fun percentilesText(row: Row, words: SettingsWords, locale: java.util.Locale): String =
    listOf("p50" to row.p50, "p95" to row.p95, "p99" to row.p99).mapNotNull { (name, bound) -> bound?.let { "$name ${boundText(it, words, locale)}" } }.joinToString(" / ")

@Composable
private fun Section(tag: String, title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().testTag(tag), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
        content()
    }
}
