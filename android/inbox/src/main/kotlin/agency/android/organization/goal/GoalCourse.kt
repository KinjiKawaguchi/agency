package agency.android.organization.goal

import agency.android.client.organization.outcomes.Outcomes
import agency.android.client.organization.outcomes.OutcomesRead
import agency.android.client.reading.Reading
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Muted
import agency.android.organization.outcomes.OutcomeTrend
import agency.android.organization.outcomes.OutcomeUi
import agency.android.organization.outcomes.OutcomesReading
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.LocalDate

/** What is known of the owner's numbers: asked and not answered yet, answered, not the viewer's to read (said nowhere), or failed (said once, above the cards). */
internal sealed interface GoalNumbers {
    data object Loading : GoalNumbers
    data class Ready(val outcomes: Outcomes) : GoalNumbers
    data object None : GoalNumbers
    data object Unread : GoalNumbers
}

internal fun goalNumbersOf(reading: OutcomesReading?): GoalNumbers = when (reading) {
    null -> GoalNumbers.None
    is Reading.Complete -> when (val answer = reading.value) {
        is OutcomesRead.Ready -> GoalNumbers.Ready(answer.outcomes)
        OutcomesRead.Denied -> GoalNumbers.None
        is OutcomesRead.Failed -> GoalNumbers.Unread
    }
    // The outcomes read gives only an answer or none yet, as the Results tab takes it: anything but an answer is still being read.
    else -> GoalNumbers.Loading
}

/** Above the cards: that the numbers are the whole org's once they are there, and that they could not be read when they could not. */
@Composable
internal fun GoalNumbersNote(numbers: GoalNumbers, words: OrganizationWords) {
    when (numbers) {
        is GoalNumbers.Ready -> Muted(words.text("results.scope"), Modifier.testTag("goal-numbers-scope"))
        GoalNumbers.Unread -> Muted(words.text("goal.numbersUnread"), Modifier.testTag("goal-numbers-unread").semantics { liveRegion = LiveRegionMode.Polite })
        GoalNumbers.Loading, GoalNumbers.None -> Unit
    }
}

/** The latest number of the KPI and its course, from the owner's numbers: bars while they are read, and nothing when they are not the viewer's. */
@Composable
internal fun GoalCourse(numbers: GoalNumbers, kpi: String, ui: OutcomeUi) {
    when (numbers) {
        GoalNumbers.Loading -> CourseLoading()
        is GoalNumbers.Ready -> numbers.outcomes.series.firstOrNull { it.kpi.id == kpi }?.let { series ->
            val latest = series.points.lastOrNull()
            Column(Modifier.fillMaxWidth().padding(top = 12.dp).testTag("goal-course-$kpi"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (latest == null) Muted(ui.words.text("results.noNumber")) else {
                    Muted(ui.words.text("goal.wholeOrg"))
                    Text(ui.format.value(series.kpi, latest.value), Modifier.testTag("goal-value-$kpi"), fontWeight = FontWeight.SemiBold,
                        style = MaterialTheme.typography.headlineSmall)
                    Muted(ui.words.text("outcomes.lastNumberIn", "date" to ui.format.day(LocalDate.parse(latest.date))))
                    Spacer(Modifier.height(8.dp))
                    OutcomeTrend(series, LocalDate.parse(numbers.outcomes.until), numbers.outcomes.days, ui)
                }
            }
        }
        GoalNumbers.None, GoalNumbers.Unread -> Unit
    }
}

/** Places for what the node has not answered yet, with no number in them. */
@Composable
private fun CourseLoading() = Column(Modifier.padding(top = 12.dp).testTag("goal-course-loading"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    listOf(0.3f to 28.dp, 1f to 120.dp).forEach { (width, height) ->
        Box(Modifier.fillMaxWidth(width).height(height).background(MaterialTheme.colorScheme.surfaceVariant, MaterialTheme.shapes.extraSmall))
    }
}
