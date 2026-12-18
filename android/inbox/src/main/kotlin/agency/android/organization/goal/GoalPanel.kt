package agency.android.organization.goal

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.outcomes.OutcomeKpi
import agency.android.client.organization.outcomes.OutcomesRead
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.goal.numbers.NumberControls
import agency.android.organization.goal.numbers.NumberTools
import agency.android.organization.budget.Muted
import agency.android.organization.outcomes.OutcomeFormat
import agency.android.organization.outcomes.OutcomeUi
import agency.android.organization.outcomes.OutcomesReading
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.LocalDate

/**
 * The targets of a unit: for each KPI that the unit or a unit above has a target for, its own target and, as a reference, the nearest one
 * above. The targets are in the signed definition the chart carries, so there is nothing to read for them: no loading, no failure. For the owner,
 * whose numbers they are, each card also carries the latest number of its KPI and its course, from the reading the Results tab makes ([outcomes]);
 * with no reading given, or one the node refused, no number is drawn.
 */
@Composable
internal fun UnitGoalPanel(chart: OrganizationChart, unit: String, plugins: agency.android.organization.plugins.PluginsReading? = null,
    outcomes: OutcomesReading? = null, numbers: NumberControls? = null) {
    val locale = LocalConfiguration.current.locales[0]
    val words = remember(locale) { OrganizationWords.forLanguage(locale.language) }
    val format = remember(locale, words) { GoalFormat(locale, words) }
    val goals = remember(chart, unit) { goalsOf(chart, unit) }
    val ui = remember(words, locale) { OutcomeUi(words, OutcomeFormat(locale, words)) {} }
    Column(Modifier.testTag("goal-panel"), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(words.text("goal.title"), style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
        if (goals.isEmpty()) NoGoals(words) else {
            Muted(words.text("goal.scope"))
            GoalNumbersNote(outcomes, words)
            goals.forEach { GoalCard(it, words, format, outcomes, ui, numbers) }
            if (goals.any { it.above != null }) Muted(words.text("goal.aboutAbove"), Modifier.testTag("goal-about-above"))
        }
        val rules = agency.android.organization.plugins.rulesOfReading(plugins, unit)
        if (rules.isNotEmpty()) agency.android.organization.plugins.RulesToKeepSection(rules, chart, goals.isNotEmpty(), words)
    }
}

@Composable
private fun NoGoals(words: OrganizationWords) = Column(Modifier.testTag("goal-empty"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    Text(words.text("goal.empty.title"), style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
    Muted(words.text("goal.empty.text"))
}

@Composable
private fun GoalCard(goal: Goal, words: OrganizationWords, format: GoalFormat, numbers: OutcomesReading?, ui: OutcomeUi, controls: NumberControls?) {
    val label = shownLabel(goal.kpi.label)
    Column(Modifier.fillMaxWidth().testTag("goal-${goal.kpi.id}"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        HorizontalDivider()
        Spacer(Modifier.height(8.dp))
        Text(label, style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
        goal.own?.let {
            Text(words.text("goal.target", "value" to format.value(goal.kpi, it.value), "date" to format.day(it.by)),
                fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.bodyLarge)
        } ?: Muted(words.text("goal.noTarget"))
        goal.above?.let {
            Muted(words.text("goal.above", "unit" to shownLabel(it.unit.label), "value" to format.value(goal.kpi, it.target.value),
                "date" to format.day(it.target.by)), Modifier.testTag("goal-above-${goal.kpi.id}"))
        }
        GoalCourse(numbers, goal.kpi.id, ui)
        if (controls != null) ownedBy(numbers, goal.kpi.id)?.let { (kpi, today) -> NumberTools(controls, kpi, today, ui) }
    }
}

/** The KPI and the node's day, when the owner's numbers have answered with this KPI: only then are the numbers the viewer's to enter and to list. */
private fun ownedBy(reading: OutcomesReading?, kpi: String): Pair<OutcomeKpi, LocalDate>? {
    val ready = (reading as? Reading.Complete)?.value as? OutcomesRead.Ready ?: return null
    val series = ready.outcomes.series.firstOrNull { it.kpi.id == kpi } ?: return null
    return series.kpi to LocalDate.parse(ready.outcomes.until)
}
