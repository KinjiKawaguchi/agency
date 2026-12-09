package agency.android.organization.budget

import agency.android.client.organization.UnitPageReads
import agency.android.client.node.Failure
import agency.android.client.organization.budget.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.state.UnitPageRoute
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.util.concurrent.atomic.AtomicInteger
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #2285: the Budget tab is there while the node may answer, and asks again only while it is open. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitBudgetRouteTest {
    @get:Rule val compose = createComposeRule()
    private val teamCalls = AtomicInteger()
    private val unitCalls = AtomicInteger()

    private fun reads(teamAnswer: () -> BudgetRead<TeamBudget>, unitsAnswer: () -> BudgetRead<UnitBudgets>) = object : BudgetReads {
        override fun team(org: String, team: String) = teamAnswer().also { teamCalls.incrementAndGet() }
        override fun units(org: String) = unitsAnswer().also { unitCalls.incrementAndGet() }
    }

    // Reads on the test's own dispatcher, so that a read the clock starts has happened when the count is checked.
    private fun show(unit: String, source: BudgetReads, funding: FundingReads? = null) = compose.setContent {
        InboxTheme { UnitPageRoute(budgetChart(), unit, UnitPageReads(states, budgets = source, funding = funding), true, EmptyCoroutineContext, onBack = {}) }
    }
    private fun tick(millis: Long) { compose.mainClock.advanceTimeBy(millis); compose.waitForIdle() }
    // A click is drawn before the clock moves, so that the reads it starts or stops are the ones the clock then runs.
    private fun SemanticsNodeInteraction.click() { performClick(); compose.waitForIdle() }

    @Test fun theOpenTabAsksAgainEveryThirtySecondsAndAClosedOneDoesNot() {
        show("dev", reads({ BudgetRead.Ready(teamBudget(3.0)) }, { BudgetRead.Ready(sampleBudgets()) }))
        compose.waitUntil(5000) { unitCalls.get() == 1 && teamCalls.get() == 2 }
        tick(65_000)
        assertEquals(1, unitCalls.get())
        compose.onNodeWithText("Budget").click()
        compose.onNodeWithTag("budget-spent").assertTextEquals("$430.25")
        tick(31_000)
        assertEquals(2 to 4, unitCalls.get() to teamCalls.get())
        compose.onNodeWithText("State").click()
        tick(65_000)
        assertEquals(2, unitCalls.get())
    }

    @Test fun aNodeThatRefusesBothReadsHasNoTabAndIsNotAskedAgain() {
        show("product", reads({ BudgetRead.Denied }, { BudgetRead.Denied }))
        compose.waitUntil(5000) { unitCalls.get() == 1 && teamCalls.get() == 4 }
        tick(65_000)
        assertEquals(1 to 4, unitCalls.get() to teamCalls.get())
        compose.onNodeWithText("Budget").assertDoesNotExist()
    }

    @Test fun aRefusalOfTheTeamsSpendWhileTheTabIsOpenEndsOnlyThatRead() = endsOnlyItsRead(teamEnds = true, BudgetRead.Denied)
    @Test fun aSignInFailureOfTheTeamsSpendEndsOnlyThatRead() = endsOnlyItsRead(teamEnds = true, BudgetRead.Failed(Failure.NOT_ADMITTED))
    @Test fun aRefusalOfTheUnitsBudgetsWhileTheTabIsOpenEndsOnlyThatRead() = endsOnlyItsRead(teamEnds = false, BudgetRead.Denied)
    @Test fun aSignInFailureOfTheUnitsBudgetsEndsOnlyThatRead() = endsOnlyItsRead(teamEnds = false, BudgetRead.Failed(Failure.NOT_ADMITTED))

    /** Dev reads two teams a round; from its second round one read answers `end`, three rounds pass with the tab open. */
    private fun endsOnlyItsRead(teamEnds: Boolean, end: BudgetRead<Nothing>) {
        show("dev", reads({ if (teamEnds && teamCalls.get() >= 2) end else BudgetRead.Ready(teamBudget(3.0)) },
            { if (!teamEnds && unitCalls.get() >= 1) end else BudgetRead.Ready(sampleBudgets()) }))
        compose.waitUntil(5000) { teamCalls.get() == 2 && unitCalls.get() == 1 }
        compose.onNodeWithText("Budget").click()
        repeat(3) { tick(31_000) }
        assertEquals(if (teamEnds) 4 to 4 else 8 to 2, teamCalls.get() to unitCalls.get())
        compose.onNodeWithText("Budget").assertExists()
    }

    @Test fun theFundingIsAskedAgainOnlyWhileTheTabIsOpenAndEndsAtItsRefusal() {
        val fundingCalls = AtomicInteger()
        val funding = FundingReads { if (fundingCalls.getAndIncrement() >= 1) BudgetRead.Denied else BudgetRead.Ready(sampleFunding()) }
        show("dev", reads({ BudgetRead.Ready(teamBudget(3.0)) }, { BudgetRead.Ready(sampleBudgets()) }), funding)
        compose.waitUntil(5000) { fundingCalls.get() == 1 && unitCalls.get() == 1 }
        tick(65_000)
        assertEquals(1, fundingCalls.get())
        compose.onNodeWithText("Budget").click()
        repeat(3) { tick(31_000) }
        assertEquals(2 to 4, fundingCalls.get() to unitCalls.get())
        compose.onNodeWithTag("budget-subscriptions").assertDoesNotExist()
    }

    @Test fun theFundingAloneKeepsTheTab() {
        show("app", reads({ BudgetRead.Denied }, { BudgetRead.Denied }), FundingReads { BudgetRead.Ready(sampleFunding()) })
        compose.waitUntil(5000) { compose.onAllNodesWithText("Budget").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Budget").click()
        compose.onNodeWithTag("budget-subscriptions").assertExists()
    }

    @Test fun aTabThatGoesAwayStopsItsReads() {
        // App has no unit below it: once its spend is refused nothing is left to show, and the units' read stops with the tab.
        show("app", reads({ if (teamCalls.get() >= 1) BudgetRead.Denied else BudgetRead.Ready(teamBudget(3.0)) }, { BudgetRead.Ready(sampleBudgets()) }))
        compose.waitUntil(5000) { teamCalls.get() == 1 && unitCalls.get() == 1 }
        compose.onNodeWithText("Budget").click()
        tick(31_000)
        compose.onNodeWithText("Budget").assertDoesNotExist()
        compose.onNodeWithTag("budget-panel").assertDoesNotExist()
        val units = unitCalls.get()
        repeat(3) { tick(31_000) }
        assertEquals(units, unitCalls.get())
    }

    @Test fun aRetryOfAnotherPartDoesNotAskARefusedReadAgain() {
        show("product", reads({ BudgetRead.Denied }, { BudgetRead.Failed(Failure.TRANSPORT) }))
        compose.waitUntil(5000) { teamCalls.get() == 4 && unitCalls.get() == 1 }
        compose.onNodeWithText("Budget").click()
        compose.onNodeWithTag("budget-retry").click()
        compose.waitUntil(5000) { unitCalls.get() == 2 }
        assertEquals(4, teamCalls.get())
    }

    @Test fun aRefusedSpendKeepsTheTabForTheAllocationAndTheOtherPartsStay() {
        show("product", reads({ BudgetRead.Denied }, { BudgetRead.Ready(sampleBudgets()) }))
        compose.waitUntil(5000) { compose.onAllNodesWithText("Budget").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Budget").click()
        compose.onNodeWithTag("budget-allocation").assertExists()
        compose.onNodeWithTag("budget-weekly").assertDoesNotExist()
        compose.onNodeWithTag("budget-breakdown").assertDoesNotExist()
    }

    @Test fun aFailedReadKeepsTheTabAndItsRetryAsksAgain() {
        show("app", reads({ BudgetRead.Failed(Failure.TRANSPORT) }, { BudgetRead.Denied }))
        compose.waitUntil(5000) { teamCalls.get() == 1 }
        compose.onNodeWithText("Budget").click()
        compose.onNodeWithTag("budget-failed").assertExists()
        compose.onNodeWithTag("budget-retry").click()
        compose.waitUntil(5000) { teamCalls.get() == 2 }
    }

    private val states = object : UnitStates {
        override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
    }
}
