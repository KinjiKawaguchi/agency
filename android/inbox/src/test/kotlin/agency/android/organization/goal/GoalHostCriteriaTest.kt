package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.client.organization.outcomes.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.compose.runtime.*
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
class GoalHostCriteriaTest {
    @get:Rule val compose = createComposeRule()
    @Test fun publicRouteWiresTheSupportedTabAndOnlyItsVisibleNumbers() {
        val calls = AtomicInteger()
        val source = source(true, calls)
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { source }, null) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("root").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("root").performClick()
        compose.onNodeWithTag("unit-page").assertExists()
        assertEquals(0, calls.get())
        compose.onNodeWithText("Targets", substring = false).performClick()
        compose.onNodeWithTag("unit-goal").assertExists()
        compose.waitUntil(5000) { calls.get() == 1 }
        compose.onNodeWithText("Results", substring = false).assertExists()
    }
    @Test fun anOldNodeNeverClaimsThatTargetsAreEmpty() {
        val source = source(false, AtomicInteger())
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { source }, null) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("root").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("root").performClick()
        compose.onNodeWithTag("unit-page").assertExists()
        compose.onNodeWithText("Targets", substring = false).assertDoesNotExist()
        compose.onNodeWithText("This unit has no targets yet").assertDoesNotExist()
    }
    private fun source(supported: Boolean, calls: AtomicInteger) = object : Organizations {
        override val account = "owner"
        override val isGuest = false
        override val targetsSupported = supported
        override val organizations = listOf(OrganizationRef("acme", "Acme"))
        override fun chart(org: String) = ChartRead.Ready(goalChart())
        override val outcomes = object : OutcomeReads { override fun read(org: String): OutcomesRead {
            assertEquals("acme", org); calls.incrementAndGet(); return OutcomesRead.Denied
        } }
        override val unitStates = object : UnitStates {
            override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
            override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
        }
    }
}
