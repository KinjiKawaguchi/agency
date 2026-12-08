package agency.android.organization.goal

import agency.android.client.organization.UnitPageReads
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.state.UnitPageRoute
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The 目標 tab is a tab of every unit page, and opening it needs no read: the chart carries the targets. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitGoalRouteTest {
    @get:Rule val compose = createComposeRule()
    private val states = object : UnitStates {
        override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?) = agency.android.client.organization.state.UnitRead.Denied
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
    }

    @Test fun theTabOpensTheUnitsTargetsAndStateComesBack() {
        compose.setContent { InboxTheme { UnitPageRoute(goalChart(), "dev", UnitPageReads(states), true, EmptyCoroutineContext, onBack = {}) } }
        compose.onNodeWithTag("goal-panel").assertDoesNotExist()
        compose.onNode(hasText("Targets") and hasClickAction()).assertIsNotSelected()
        compose.onNode(hasText("Targets") and hasClickAction()).performClick()
        compose.onNode(hasText("Targets") and hasClickAction()).assertIsSelected()
        compose.onNodeWithTag("goal-panel").assertExists()
        compose.onNodeWithText("Target 45%, by Jan 31, 2027").assertExists()
        compose.onNodeWithText("State").performClick()
        compose.onNodeWithTag("goal-panel").assertDoesNotExist()
    }

    @Test fun everyTabFitsOnAPhoneWithoutScrolling() {
        compose.setContent { InboxTheme { UnitPageRoute(goalChart(), "dev", UnitPageReads(states), true, EmptyCoroutineContext, onBack = {}) } }
        val page = compose.onNodeWithTag("unit-page").fetchSemanticsNode().boundsInRoot
        val tab = compose.onNodeWithText("Targets").fetchSemanticsNode().boundsInRoot
        assertTrue("the last tab is cut off: $tab in $page", tab.right <= page.right)
    }
}
