package agency.android.organization.outcomes

import agency.android.client.organization.UnitPageReads
import agency.android.client.node.Failure
import agency.android.client.organization.outcomes.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.goal.goalChart
import agency.android.organization.state.UnitPageRoute
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The Results tab is the owner's: it is there only where the node gives the numbers, and a refusal takes it away without a word. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitOutcomesRouteTest {
    @get:Rule val compose = createComposeRule()
    private val states = object : UnitStates {
        override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
    }
    private val asked = mutableListOf<Pair<String, Int>>()
    private var answers = mutableListOf<OutcomesRead>()
    private fun source(vararg given: OutcomesRead) = OutcomesReads { org, days ->
        asked += org to days
        answers.removeFirstOrNull() ?: given.last()
    }.also { answers = given.toMutableList() }
    private fun show(outcomes: OutcomesReads?) = compose.setContent {
        InboxTheme { UnitPageRoute(goalChart(), "dev", UnitPageReads(states, outcomes = outcomes), true, EmptyCoroutineContext, onBack = {}) }
    }
    private val results get() = hasText("Results") and hasClickAction()

    @Test fun theOwnerHasTheTabAndItOpensTheNumbersOfNinetyDays() {
        show(source(OutcomesRead.Ready(outcomes(*sampleSeries))))
        compose.waitUntil { compose.onAllNodes(results).fetchSemanticsNodes().isNotEmpty() }
        compose.onNode(results).performClick()
        compose.onNode(results).assertIsSelected()
        compose.onNodeWithTag("outcomes-panel").assertExists()
        compose.onNodeWithTag("outcome-revenue").assertExists()
        assertEquals(listOf("acme" to 90), asked)
        compose.onNodeWithText("State").performClick()
        compose.onNodeWithTag("outcomes-panel").assertDoesNotExist()
    }

    @Test fun aRefusalOfTheNumbersLeavesNoTabAndAsksNoMore() {
        show(source(OutcomesRead.Denied))
        compose.waitForIdle()
        compose.onNode(results).assertDoesNotExist()
        compose.onNodeWithTag("outcomes-panel").assertDoesNotExist()
        assertEquals(1, asked.size)
    }

    @Test fun aSourceThatIsNotThereLeavesNoTabAndAsksNothing() {
        show(null)
        compose.waitForIdle()
        compose.onNode(results).assertDoesNotExist()
        assertEquals(emptyList<Pair<String, Int>>(), asked)
    }

    @Test fun aFailedReadKeepsTheTabWithItsRetryAndTheRetryReadsAgain() {
        show(source(OutcomesRead.Failed(Failure.REJECTED), OutcomesRead.Ready(outcomes(*sampleSeries))))
        compose.waitUntil { compose.onAllNodes(results).fetchSemanticsNodes().isNotEmpty() }
        compose.onNode(results).performClick()
        compose.onNodeWithTag("outcomes-failed").assertExists()
        compose.onNodeWithTag("outcomes-retry").performClick()
        compose.waitUntil { compose.onAllNodesWithTag("outcome-revenue").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("outcomes-failed").assertDoesNotExist()
        assertEquals(2, asked.size)
    }
}
