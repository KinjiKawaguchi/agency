package agency.android.organization.state

import kotlin.coroutines.EmptyCoroutineContext
import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.reading.Reading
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

/** Criteria for #2267. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitPageTest {
    @get:Rule val compose = createComposeRule()
    @Test fun phoneNameOpensStateAndBackReturnsToTreeWhileFoldDoesNotNavigate() {
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(EmptyStates), EmptyCoroutineContext) } }
        compose.onNodeWithContentDescription("Fold Product").performClick()
        compose.onNodeWithTag("unit-page").assertDoesNotExist()
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithTag("unit-page").assertExists()
        compose.onNodeWithTag("org-tree").assertDoesNotExist()
        compose.onNodeWithText("State").assertIsSelected()
        val layout = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
        compose.onNodeWithText("State").performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult) { it(layout) }
        assertEquals(1, layout.single().lineCount)
        listOf("Tasks", "Budget", "Results").forEach { compose.onNodeWithText(it).assertDoesNotExist() }
        compose.onNodeWithText("Targets").assertExists()
        compose.onNodeWithText("Units").performClick()
        compose.onNodeWithTag("org-tree").assertExists()
    }
    @Test @Config(qualifiers = "en-w1200dp-h900dp") fun wideNameKeepsTreeBesideTheUnitPage() {
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(EmptyStates), EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        val tree = compose.onNodeWithTag("org-tree").fetchSemanticsNode().boundsInRoot
        val page = compose.onNodeWithTag("unit-page").fetchSemanticsNode().boundsInRoot
        assertTrue(tree.right <= page.left)
        compose.onNodeWithText("Units").assertDoesNotExist()
    }
    @Test fun pendingOrFailedEventsNeverClaimNothingHappenedAndDeniedHasNoRetryLoop() {
        var flows by mutableStateOf(mapOf("App" to FlowReading()))
        compose.setContent { InboxTheme { UnitStatePanel(sample(), "Product", emptyMap(), flows) } }
        compose.onNodeWithTag("unit-events-loading").assertExists()
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertDoesNotExist()
        compose.runOnIdle { flows = mapOf("App" to FlowReading().answered(UnitRead.Failed(Failure.TRANSPORT))) }
        compose.onNodeWithText("What happened in App cannot be read yet.").assertExists()
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertDoesNotExist()
        compose.runOnIdle { flows = mapOf("App" to FlowReading().answered(UnitRead.Ready(emptyPage))) }
        compose.onNodeWithText("Nothing has happened in this unit yet.").assertExists()
    }
    @Test fun noAgentIsDifferentFromAnAgentWhoseStateCannotBeRead() {
        val chart = sample().copy(members = listOf(ChartMember("a", "Reviewer", ChartMemberKind.AGENT,
            null, "App", null, emptyList(), "App")))
        compose.setContent { InboxTheme { UnitStatePanel(chart, "Product", mapOf("App" to UnitRead.Denied), emptyMap()) } }
        compose.onNodeWithText("Reviewer").assertExists().assertHasNoClickAction()
        compose.onNodeWithText("Its state cannot be read").assertExists()
        compose.onNodeWithText("No agent gives a state.").assertDoesNotExist()
    }
    private fun ready() = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"),
        Reading.Complete(ChartRead.Ready(sample())))))
    private fun sample() = chart().copy(units = listOf(unit("Product"), unit("App", "Product").copy(team = ChartTeam("node"))))
    private object EmptyStates : UnitStates {
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Ready(emptyPage)
    }
    companion object { val emptyPage = ActivityPage("2026-12-04T11:00:00Z", emptyList(), false, "2026-12-04T11:00:00Z") }
}
