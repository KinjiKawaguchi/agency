package agency.android.organization.goal

import agency.android.client.organization.outcomes.OutcomesRead
import agency.android.client.reading.Reading
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Muted
import agency.android.organization.outcomes.OutcomeTrend
import agency.android.organization.outcomes.OutcomeUi
import agency.android.organization.outcomes.OutcomesReading
import agency.android.organization.outcomes.SourceUnread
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

/**
 * Above the cards: that the numbers are the whole org's once they are there, and that they could not be read when they could not. A node that
 * refuses the numbers, and a page with no reading, say nothing.
 */
@Composable
internal fun GoalNumbersNote(reading: OutcomesReading?, words: OrganizationWords) {
    when ((reading as? Reading.Complete)?.value) {
        is OutcomesRead.Ready -> Muted(words.text("results.scope"), Modifier.testTag("goal-numbers-scope"))
        is OutcomesRead.Failed -> Muted(words.text("goal.numbersUnread"), Modifier.testTag("goal-numbers-unread").semantics { liveRegion = LiveRegionMode.Polite })
        OutcomesRead.Denied, null -> Unit
    }
}

/**
 * The latest number of the KPI and its course, from the owner's numbers: bars while they are read, and nothing when they are not the viewer's, when
 * they could not be read (said once above the cards) or when no reading is given. A reading that is not an answer is still being read, as the Results
 * tab takes it.
 */
@Composable
internal fun GoalCourse(reading: OutcomesReading?, kpi: String, ui: OutcomeUi) {
    if (reading == null) return
    if (reading !is Reading.Complete) return CourseLoading()
    val answer = reading.value as? OutcomesRead.Ready ?: return
    val series = answer.outcomes.series.firstOrNull { it.kpi.id == kpi } ?: return
    val latest = series.points.lastOrNull()
    Column(Modifier.fillMaxWidth().padding(top = 12.dp).testTag("goal-course-$kpi"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        SourceUnread(series, ui)
        if (latest == null) Muted(ui.words.text("results.noNumber")) else {
            Muted(ui.words.text("goal.wholeOrg"))
            Text(ui.format.value(series.kpi, latest.value), Modifier.testTag("goal-value-$kpi"), fontWeight = FontWeight.SemiBold,
                style = MaterialTheme.typography.headlineSmall)
            Muted(ui.words.text("outcomes.lastNumberIn", "date" to ui.format.day(LocalDate.parse(latest.date))))
            Spacer(Modifier.height(8.dp))
            OutcomeTrend(series, LocalDate.parse(answer.outcomes.until), answer.outcomes.days, ui)
        }
    }
}

/** Places for what the node has not answered yet, with no number in them. */
@Composable
private fun CourseLoading() = Column(Modifier.padding(top = 12.dp).testTag("goal-course-loading"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    listOf(0.3f to 28.dp, 1f to 120.dp).forEach { (width, height) ->
        Box(Modifier.fillMaxWidth(width).height(height).background(MaterialTheme.colorScheme.surfaceVariant, MaterialTheme.shapes.extraSmall))
    }
}
