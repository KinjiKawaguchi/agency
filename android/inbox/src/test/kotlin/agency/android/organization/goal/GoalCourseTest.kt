package agency.android.organization.goal

import agency.android.client.node.Failure
import agency.android.client.organization.outcomes.KpiSeries
import agency.android.client.organization.outcomes.OutcomesRead
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.outcomes.OutcomesReading
import agency.android.organization.outcomes.outcomes
import agency.android.organization.outcomes.sampleSeries
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import java.text.Normalizer
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The owner's latest number and course sit in the card of their KPI, from the reading the Results tab makes, and nowhere the numbers are not the viewer's. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class GoalCourseTest {
    @get:Rule val compose = createComposeRule()
    private fun show(reading: OutcomesReading?) = compose.setContent { InboxTheme { UnitGoalPanel(goalChart(), "product", null, reading) } }
    private fun ready(vararg series: KpiSeries) = Reading.Complete(OutcomesRead.Ready(outcomes(*series))) as OutcomesReading
    private fun textOf(tag: String) = Normalizer.normalize(
        compose.onNodeWithTag(tag).fetchSemanticsNode().config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }.orEmpty(),
        Normalizer.Form.NFKC)

    @Test fun eachKpiCardCarriesItsLatestNumberItsDayAndItsCourse() {
        show(ready(*sampleSeries))
        assertEquals("¥1,350,000", textOf("goal-value-revenue"))
        assertEquals("41.5%", textOf("goal-value-activation"))
        compose.onNodeWithText("Last number entered: Nov 20").assertExists()
        compose.onNodeWithText("Last number entered: Nov 24").assertExists()
        compose.onNodeWithTag("outcome-trend-revenue").assertExists()
        compose.onNodeWithTag("outcome-trend-activation").assertExists()
        compose.onAllNodesWithText("Whole org").assertCountEquals(2)
    }

    @Test fun aGoalsKpiSaysThatItsPluginCannotBeReadWithANumberAndWithoutOne() {
        val (withNumber, other) = sampleSeries
        show(ready(withNumber.copy(unread = true), other.copy(points = emptyList(), before = null, unread = true)))
        compose.onAllNodesWithText("Plugin: Cannot be read").assertCountEquals(2)
        assertEquals("¥1,350,000", textOf("goal-value-revenue"))
    }

    @Test fun theNumbersAreSaidToBeTheWholeOrgsAboveTheCardsAndTheTargetsStayWhereTheyWere() {
        show(ready(*sampleSeries))
        compose.onNodeWithTag("goal-numbers-scope").assertTextEquals("These numbers are for the whole org. Numbers for individual units are not available yet.")
        compose.onNodeWithTag("goal-numbers-unread").assertDoesNotExist()
        compose.onNodeWithText("Target 41.5%, by Mar 31, 2027").assertExists()
    }

    @Test fun aKpiWithNoNumberSaysSoAndDrawsNoValueOrCourse() {
        show(ready(sampleSeries[0], KpiSeries(sampleSeries[1].kpi, emptyList(), null)))
        compose.onNodeWithTag("goal-course-activation").assertExists()
        compose.onNodeWithText("No number has been entered yet.").assertExists()
        compose.onAllNodesWithText("Whole org").assertCountEquals(1)
        compose.onNodeWithTag("goal-value-activation").assertDoesNotExist()
        compose.onNodeWithTag("outcome-trend-activation").assertDoesNotExist()
        compose.onNodeWithTag("goal-value-revenue").assertExists()
    }

    @Test fun aKpiTheNumbersDoNotCarryDrawsNothingForIt() {
        show(ready(sampleSeries[0]))
        compose.onNodeWithTag("goal-course-activation").assertDoesNotExist()
        compose.onNodeWithTag("goal-value-activation").assertDoesNotExist()
        compose.onNodeWithTag("goal-value-revenue").assertExists()
    }

    @Test fun whileTheNumbersAreReadTheCardsHaveBarsAndNoNumber() {
        show(Reading.Loading)
        compose.onAllNodesWithTag("goal-course-loading").assertCountEquals(2)
        compose.onAllNodesWithTag("goal-course-loading")[0].assertHeightIsAtLeast(100.dp)
        compose.onNodeWithTag("goal-value-revenue").assertDoesNotExist()
        compose.onNodeWithTag("goal-numbers-scope").assertDoesNotExist()
        compose.onNodeWithText("Target 41.5%, by Mar 31, 2027").assertExists()
    }

    @Test fun aNodeThatRefusesTheNumbersDrawsNothingAndSaysNothing() {
        show(Reading.Complete(OutcomesRead.Denied))
        compose.onNodeWithTag("goal-numbers-scope").assertDoesNotExist()
        compose.onNodeWithTag("goal-numbers-unread").assertDoesNotExist()
        compose.onNodeWithText("The numbers of the KPIs could not be read.").assertDoesNotExist()
        compose.onNodeWithText("These numbers are for the whole org", substring = true).assertDoesNotExist()
        compose.onNodeWithTag("goal-course-revenue").assertDoesNotExist()
        compose.onNodeWithTag("goal-course-loading").assertDoesNotExist()
        compose.onNodeWithText("Target 41.5%, by Mar 31, 2027").assertExists()
    }

    @Test fun aFailedReadIsSaidOnceAboveTheCardsWithNoNumberInThem() {
        show(Reading.Complete(OutcomesRead.Failed(Failure.TRANSPORT)))
        compose.onNodeWithTag("goal-numbers-unread").assertTextEquals("The numbers of the KPIs could not be read.")
        compose.onNodeWithTag("goal-numbers-scope").assertDoesNotExist()
        compose.onNodeWithTag("goal-course-revenue").assertDoesNotExist()
        compose.onNodeWithTag("goal-value-revenue").assertDoesNotExist()
        compose.onNodeWithTag("goal-course-loading").assertDoesNotExist()
    }

    @Test fun withNoReadingGivenNothingOfTheNumbersIsDrawn() {
        show(null)
        compose.onNodeWithTag("goal-course-revenue").assertDoesNotExist()
        compose.onNodeWithTag("goal-course-loading").assertDoesNotExist()
        compose.onNodeWithTag("goal-numbers-unread").assertDoesNotExist()
        compose.onNodeWithText("Target 41.5%, by Mar 31, 2027").assertExists()
    }
}
