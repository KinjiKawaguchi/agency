package agency.android.organization.outcomes

import agency.android.client.organization.ChartKpi
import agency.android.client.organization.ChartTarget
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.outcomes.*
import agency.android.client.reading.Reading
import agency.android.inbox.LocalInboxWarningColor
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Muted
import agency.android.organization.goal.GoalFormat
import agency.android.organization.goal.goalsOf
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import java.time.LocalDate

/** The words and the writing of a figure that every part of the tab shares. */
internal data class OutcomeUi(val words: OrganizationWords, val format: OutcomeFormat, val onRetry: () -> Unit)

/**
 * The KPIs the unit has a target for and how they stand: the target is the unit's, the numbers are the whole org's. Each KPI says its target,
 * which way is better, its latest number, how it moved from the number before the period and its trend. An org with no KPI and a unit with no
 * target say so, with nothing read for them. Loading and failure are the tab's own; the owner alone reads the numbers, so a node that refuses
 * them takes the tab away before this is drawn.
 */
@Composable
internal fun UnitOutcomesPanel(chart: OrganizationChart, unit: String, reading: OutcomesReading, onRetry: () -> Unit) {
    val locale = LocalConfiguration.current.locales[0]
    val words = remember(locale) { OrganizationWords.forLanguage(locale.language) }
    val ui = OutcomeUi(words, remember(locale, words) { OutcomeFormat(locale, words) }, onRetry)
    val targets = remember(chart, unit) { goalsOf(chart, unit).mapNotNull { goal -> goal.own?.let { goal.kpi to it } } }
    val goalFormat = remember(locale, words) { GoalFormat(locale, words) }
    Column(Modifier.testTag("outcomes-panel"), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        val answer = (reading as? Reading.Complete)?.value
        when {
            chart.kpis.isEmpty() || (answer is OutcomesRead.Ready && answer.outcomes.series.isEmpty()) -> NoKpis(words)
            targets.isEmpty() -> NoTargets(words)
            else -> {
                Text(words.text("results.title"), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
                Muted(words.text("results.scope"))
                when (answer) {
                    null -> OutcomesLoading()
                    is OutcomesRead.Ready -> answer.outcomes.let { outcomes ->
                        targets.forEach { (kpi, target) ->
                            outcomes.series.find { it.kpi.id == kpi.id }?.let {
                                KpiCard(it, targetLine(kpi, target, words, goalFormat), LocalDate.parse(outcomes.until), outcomes.days, ui)
                            }
                        }
                    }
                    is OutcomesRead.Failed -> OutcomesFailed(ui)
                    OutcomesRead.Denied -> Unit
                }
            }
        }
    }
}

@Composable
private fun NoKpis(words: OrganizationWords) = Column(Modifier.testTag("outcomes-empty"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    Text(words.text("results.empty.title"), style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
    Muted(words.text("results.empty.text"))
}

@Composable
private fun NoTargets(words: OrganizationWords) = Column(Modifier.testTag("outcomes-no-target"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    Text(words.text("results.noTarget.title"), style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
    Muted(words.text("results.noTarget.text"))
}

private fun targetLine(kpi: ChartKpi, target: ChartTarget, words: OrganizationWords, format: GoalFormat) =
    words.text("goal.target", "value" to format.value(kpi, target.value), "date" to format.day(target.by))

/** Places for what the node has not answered yet, with no number in them. */
@Composable
private fun OutcomesLoading() = Column(Modifier.testTag("outcomes-loading"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    listOf(0.3f, 0.5f, 1f).forEach {
        Box(Modifier.fillMaxWidth(it).height(if (it == 1f) 96.dp else 14.dp).background(MaterialTheme.colorScheme.surfaceVariant, MaterialTheme.shapes.extraSmall))
    }
}

@Composable
private fun OutcomesFailed(ui: OutcomeUi) = Column(Modifier.testTag("outcomes-failed")) {
    Text(ui.words.text("readFailed"))
    TextButton(ui.onRetry, Modifier.testTag("outcomes-retry")) { Text(ui.words.text("retry")) }
}

/** One KPI: the unit's target, which way is better, the latest number, how it moved from the number before the period (the baseline), and its trend. */
@Composable
private fun KpiCard(series: KpiSeries, target: String, until: LocalDate, days: Int, ui: OutcomeUi) {
    val kpi = series.kpi
    val latest = series.points.lastOrNull()
    Column(Modifier.fillMaxWidth().testTag("outcome-${kpi.id}"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        HorizontalDivider()
        Spacer(Modifier.height(8.dp))
        Text(kpi.label, style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
        Text(target, Modifier.testTag("outcome-target-${kpi.id}"), style = MaterialTheme.typography.bodyLarge)
        kpi.goodWhen?.let { Muted(ui.words.text(if (it == GoodWhen.HIGHER) "outcomes.higher" else "outcomes.lower")) }
        SourceGap(series, ui)
        if (latest == null) NoNumber(series, ui) else {
            Text(ui.format.value(kpi, latest.value), Modifier.testTag("outcome-value-${kpi.id}"), fontWeight = FontWeight.SemiBold,
                style = MaterialTheme.typography.headlineSmall)
            Muted(ui.words.text("outcomes.lastNumberIn", "date" to ui.format.day(LocalDate.parse(latest.date))))
            series.before?.let { MovementLine(series, it, latest.value, ui) }
        }
        if (series.points.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            OutcomeTrend(series, until, days, ui)
        }
    }
}

/** Why the plugin the number comes from has none to give, in the words of a plugin's panel; nothing otherwise. */
@Composable
internal fun SourceGap(series: KpiSeries, ui: OutcomeUi) {
    val why = if (series.unread) "plugins.unread" else series.uncounted?.let { "plugins.uncounted.${it.word}" } ?: return
    Muted("${ui.words.text("plugins.kind")}: ${ui.words.text(why)}")
}

@Composable
private fun NoNumber(series: KpiSeries, ui: OutcomeUi) {
    val before = series.before
    Muted(ui.words.text(if (before == null) "results.noNumber" else "outcomes.noNumbers"))
    if (before != null) Muted(ui.words.text("outcomes.lastNumber", "value" to ui.format.value(series.kpi, before.value),
        "date" to ui.format.day(LocalDate.parse(before.date))))
}

/** A Japanese word with a word joiner between its characters, so that a line ends before or after it and never inside; an English word has no such break. */
private fun whole(word: String) = if (word.all { it.code < 128 }) word else word.toList().joinToString("\u2060")

/** The movement from the baseline to the latest number; coloured only when the node says which way is better. */
@Composable
private fun MovementLine(series: KpiSeries, from: NumberOnDay, to: Double, ui: OutcomeUi) {
    val kpi = series.kpi
    val words = ui.words
    val change = to - from.value
    val movement = movementOf(from.value, to, kpi.goodWhen, ui.format.isNoChange(kpi, change))
    val base = ui.format.value(kpi, from.value)
    val date = ui.format.day(LocalDate.parse(from.date))
    val text = if (movement.direction == Direction.UNCHANGED) words.text("outcomes.movement.same", "base" to base, "date" to date)
        else words.text("outcomes.movement.from", "word" to words.text("outcomes.movement.${movement.direction.name.lowercase()}"),
            "change" to ui.format.change(kpi, change), "size" to ui.format.size(kpi, change), "base" to base, "date" to date)
    val color = when (movement.quality) {
        Quality.BETTER -> MaterialTheme.colorScheme.primary
        Quality.WORSE -> LocalInboxWarningColor.current
        null -> MaterialTheme.colorScheme.onSurfaceVariant
    }
    // The quality follows the sentence in the same line, in bold.
    val line = buildAnnotatedString {
        append(text)
        movement.quality?.let {
            append(" ")
            withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(whole(words.text("outcomes.movement.${it.name.lowercase()}"))) }
        }
    }
    Text(line, Modifier.testTag("outcome-move-${kpi.id}"), color = color, style = MaterialTheme.typography.bodyMedium)
}
