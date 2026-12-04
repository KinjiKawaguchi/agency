package agency.android.organization.goal

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.outcomes.*
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.outcomes.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

internal sealed interface GoalNumbers {
    data object Loading : GoalNumbers
    data class Answer(val read: OutcomesRead) : GoalNumbers
}
@Composable
internal fun GoalPanel(chart: OrganizationChart, unit: String, numbers: GoalNumbers) {
    val language = LocalConfiguration.current.locales[0].language
    val words = OrganizationWords.forLanguage(language)
    val goals = goalsOf(chart, unit)
    Column(Modifier.fillMaxWidth().testTag("unit-goal"), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(words.text("goal.title"), fontSize = 16.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
        GoalMuted(words.text("goal.scope"), small = true)
        if (goals.isEmpty()) {
            Text(words.text("goal.empty.title"), fontWeight = FontWeight.SemiBold)
            GoalMuted(words.text("goal.empty.text"))
        } else {
            if ((numbers as? GoalNumbers.Answer)?.read is OutcomesRead.Failed)
                GoalMuted(words.text("goal.numbersUnread"), modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            if ((numbers as? GoalNumbers.Answer)?.read is OutcomesRead.Ready) GoalMuted(words.text("results.scope"), small = true)
            goals.forEach { goal -> GoalCard(goal, numbers, words, language) }
            if (goals.any { it.above != null }) GoalMuted(words.text("goal.aboutAbove"), small = true)
        }
    }
}
@Composable
private fun GoalCard(goal: Goal, numbers: GoalNumbers, words: OrganizationWords, language: String) {
    Column(Modifier.fillMaxWidth().padding(bottom = 14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        HorizontalDivider()
        Spacer(Modifier.height(4.dp))
        Text(shownLabel(goal.kpi.label), fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
        val own = goal.own
        if (own == null) GoalMuted(words.text("goal.noTarget"))
        else Text(words.text("goal.target", "value" to kpiValue(own.value.toDouble(), goal.kpi, language),
            "date" to kpiDate(own.by, language)), fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
        goal.above?.let { above -> GoalMuted(words.text("goal.above", "unit" to shownLabel(above.unit.label),
            "value" to kpiValue(above.target.value.toDouble(), goal.kpi, language), "date" to kpiDate(above.target.by, language)), small = true) }
        GoalCourse(goal.kpi.id, numbers, words, language)
    }
}
@Composable
private fun GoalCourse(id: String, numbers: GoalNumbers, words: OrganizationWords, language: String) {
    if (numbers == GoalNumbers.Loading) {
        Column(Modifier.fillMaxWidth().padding(top = 16.dp).testTag("goal-numbers-loading")) {
            LinearProgressIndicator(Modifier.fillMaxWidth()); Spacer(Modifier.height(160.dp))
        }
        return
    }
    val outcomes = ((numbers as? GoalNumbers.Answer)?.read as? OutcomesRead.Ready)?.value ?: return
    val series = outcomes.series.find { it.kpi.id == id } ?: return
    val latest = series.points.lastOrNull()
    if (latest == null) { GoalMuted(words.text("results.noNumber")); return }
    Column(Modifier.fillMaxWidth().padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        GoalMuted(words.text("goal.wholeOrg"), small = true)
        Text(kpiValue(latest.value, series.kpi, language), fontSize = 34.sp, fontWeight = FontWeight.SemiBold)
        GoalMuted(words.text("outcomes.lastNumberIn", "date" to kpiDate(latest.date, language, short = true)), small = true)
        KpiCourse(series, outcomes.until, outcomes.days, language)
    }
}
@Composable
private fun GoalMuted(text: String, small: Boolean = false, modifier: Modifier = Modifier) =
    Text(text, modifier, color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = if (small) 12.sp else 14.sp)
