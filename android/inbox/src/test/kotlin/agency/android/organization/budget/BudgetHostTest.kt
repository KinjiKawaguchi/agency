package agency.android.organization.budget

import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.atomic.AtomicInteger

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class BudgetHostTest {
    @get:Rule val compose = createComposeRule()
    @Test fun publicRouteReadsOnlyAfterOpeningAndChildLinkKeepsBudgetSelected() {
        val reads = AtomicInteger()
        val source = object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", "Acme"))
            override fun chart(org: String) = ChartRead.Ready(agency.android.organization.budget.chart())
            override val unitBudgets = object : UnitBudgetReads by BudgetSource() {
                override fun units(org: String): BudgetRead<UnitBudgets> {
                    assertEquals("acme", org); reads.incrementAndGet(); return BudgetRead.Ready(budgets())
                }
            }
            override val unitStates = object : UnitStates {
                override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
                override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
            }
        }
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { source }, null) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("root").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(0, reads.get())
        compose.onNodeWithText("root").performClick()
        compose.onNodeWithTag("unit-page").assertExists()
        compose.waitUntil(5000) { reads.get() == 1 }
        compose.onNodeWithText("Budget", substring = false).performClick()
        compose.onNodeWithText("Targets").assertDoesNotExist(); compose.onNodeWithText("Results").assertDoesNotExist()
        compose.onNodeWithTag("budget-unit-app").performScrollTo().performClick()
        compose.onNodeWithText("Budget", substring = false).assertIsSelected()
        compose.waitUntil(5000) { reads.get() >= 2 }
        compose.onNodeWithText("Budget", substring = false).assertIsSelected()
        compose.onNodeWithText("app", substring = false).assertExists().assertHasNoClickAction()
        compose.onNodeWithTag("budget-spent").assertExists()
    }
}
