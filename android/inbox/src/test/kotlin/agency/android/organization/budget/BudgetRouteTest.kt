package agency.android.organization.budget

import agency.android.client.organization.budget.*
import agency.android.client.organization.state.*
import agency.android.organization.state.UnitPageRoute
import agency.android.inbox.InboxTheme
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class BudgetRouteTest {
    @get:Rule val compose = createComposeRule()
    @Test fun tabHasContentAndHidesOnlyAfterEveryPartIsRefused() {
        var source by mutableStateOf<UnitBudgetReads>(BudgetSource())
        compose.setContent { InboxTheme { UnitPageRoute(chart(), "app", states, true, {}, budgets = source) } }
        compose.onNodeWithText("Budget", substring = false).performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithTag("budget-spent").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Goals").assertDoesNotExist()
        compose.runOnIdle { source = BudgetSource(denied = true) }
        compose.waitUntil(5000) { compose.onAllNodesWithText("Budget", substring = false).fetchSemanticsNodes().isEmpty() }
        compose.onNodeWithText("State").assertExists()
        compose.onNodeWithTag("budget-spent").assertDoesNotExist()
    }
    @Test fun deniedReadsStopPollingWithoutHidingAnotherReadablePart() {
        val denied = AtomicInteger()
        val source = object : UnitBudgetReads by BudgetSource() {
            override fun funding(org: String): BudgetRead<BudgetFunding> { denied.incrementAndGet(); return BudgetRead.Denied }
        }
        compose.setContent { InboxTheme { UnitPageRoute(chart(), "app", states, true, {}, budgets = source) } }
        compose.waitUntil(5000) { denied.get() == 1 }
        compose.onNodeWithText("Budget", substring = false).performClick()
        compose.mainClock.advanceTimeBy(65_000); compose.waitForIdle()
        assertEquals(1, denied.get())
        compose.onNodeWithText("Budget", substring = false).assertExists()
    }
    @Test fun latePrivateAnswerCannotCrossSourceReplacement() {
        val started = CountDownLatch(1); val release = CountDownLatch(1); val finished = CountDownLatch(1)
        var source by mutableStateOf<UnitBudgetReads>(object : UnitBudgetReads by BudgetSource() {
            override fun units(org: String): BudgetRead<UnitBudgets> {
                started.countDown()
                try { check(release.await(10, TimeUnit.SECONDS)); return BudgetRead.Ready(budgets()) }
                finally { finished.countDown() }
            }
        })
        compose.setContent { InboxTheme { UnitPageRoute(chart(), "app", states, true, {}, budgets = source) } }
        try {
            assertTrue(started.await(5, TimeUnit.SECONDS))
            compose.runOnIdle { source = BudgetSource(denied = true) }
            compose.waitUntil(5000) { compose.onAllNodesWithText("Budget", substring = false).fetchSemanticsNodes().isEmpty() }
        } finally { release.countDown() }
        assertTrue(finished.await(5, TimeUnit.SECONDS)); compose.waitForIdle()
        compose.onNodeWithTag("budget-spent").assertDoesNotExist()
        compose.onNodeWithText("Budget", substring = false).assertDoesNotExist()
    }
    private val states = object : UnitStates {
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
    }
}
internal class BudgetSource(private val denied: Boolean = false) : UnitBudgetReads {
    override fun units(org: String): BudgetRead<UnitBudgets> = if (denied) BudgetRead.Denied else BudgetRead.Ready(budgets())
    override fun team(org: String, team: String): BudgetRead<TeamBudget> = BudgetRead.Denied
    override fun funding(org: String): BudgetRead<BudgetFunding> = BudgetRead.Denied
}
