package agency.android.organization

import agency.android.client.reading.*

import agency.android.client.organization.*
import agency.android.client.node.Failure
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

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class OrganizationTreeScreenTest {
    @get:Rule val compose = createComposeRule()
    private fun branch(id: String, answer: ChartRead) = OrganizationBranch(OrganizationRef(id, id), Reading.Complete(answer))
    private fun ready(vararg branches: OrganizationBranch) = Reading.Complete(branches.toList())
    private fun show(read: OrganizationTreeRead, retry: (String?) -> Unit = {}, select: (String, String) -> Unit = { _, _ -> }) {
        compose.setContent { InboxTheme { OrganizationTreeScreen(read, retry, select) } }
    }
    @Test fun loadingNeverClaimsAnEmptyTreeAndFailureOffersReload() {
        var read: OrganizationTreeRead by mutableStateOf(Reading.Loading)
        var retries = 0
        compose.setContent { InboxTheme { OrganizationTreeScreen(read, { retries++ }, { _, _ -> }) } }
        compose.onNodeWithTag("org-loading").assertExists()
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
        compose.runOnIdle { read = Reading.Unreadable(listOf(Failure("organization read failed"))) }
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, retries)
    }
    @Test fun allOrganizationsStayVisibleAndTheSelectionKeepsItsOrganization() {
        var selected: Pair<String, String>? = null
        show(ready(branch("one", ChartRead.Ready(chart("one"))), branch("two", ChartRead.Ready(chart("two")))),
            select = { org, unit -> selected = org to unit })
        compose.onNodeWithText("one").assertExists()
        compose.onNodeWithText("two").assertExists()
        compose.onAllNodesWithText("App")[1].performClick()
        assertEquals("two" to "App", selected)
    }
    @Test fun failedAndLoadingOrganizationsDoNotEraseTheReadyOne() {
        var retried: String? = null
        show(ready(branch("one", ChartRead.Ready(chart("one"))), branch("two", ChartRead.Failed(Failure.TRANSPORT)),
            OrganizationBranch(OrganizationRef("three", "three"), Reading.Loading)), retry = { retried = it })
        compose.onNodeWithText("App").assertExists()
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
        compose.onNodeWithText("Read again").performClick()
        assertEquals("two", retried)
        compose.onNodeWithTag("org-loading-three").assertExists()
    }
    @Test fun deniedIsHiddenAndUnsupportedIsNotEmpty() {
        show(ready(branch("denied", ChartRead.Denied), branch("old", ChartRead.Unsupported)))
        compose.onNodeWithText("denied").assertDoesNotExist()
        compose.onNodeWithText("The home node looks too old").assertExists()
        compose.onNodeWithText("Nothing yet").assertDoesNotExist()
        compose.onNodeWithText("Read again").assertDoesNotExist()
    }
    @Test fun onlyAReadEmptyChartShowsTheEmptyWords() {
        show(ready(branch("empty", ChartRead.Ready(chart("empty", emptyList())))))
        compose.onNodeWithText("Nothing yet").assertExists()
        compose.onNodeWithText("Units appear here once the org has them.").assertExists()
    }
    @Test fun foldingOneOrganizationDoesNotFoldTheOthersSameUnit() {
        show(ready(branch("one", ChartRead.Ready(chart("one"))), branch("two", ChartRead.Ready(chart("two")))))
        compose.onAllNodesWithContentDescription("Fold Product")[0].performClick()
        compose.onAllNodesWithText("App").assertCountEquals(1)
        compose.onNodeWithContentDescription("Open Product").performClick()
        compose.onAllNodesWithText("App").assertCountEquals(2)
    }
    @Test fun pagingRevealsTheNextTwentyChildrenOnly() {
        val units = listOf(unit("root")) + (0 until 60).map { unit("child-$it", "root") }
        show(ready(branch("one", ChartRead.Ready(chart("one", units)))))
        compose.onNodeWithTag("org-tree").performScrollToNode(hasText("Show 20 more (40 left)"))
        compose.onNodeWithText("Show 20 more (40 left)").performClick()
        compose.onNodeWithTag("org-tree").performScrollToNode(hasText("Show 20 more (20 left)"))
        compose.onNodeWithText("Show 20 more (20 left)").assertExists()
    }
    @Test fun deepScrollKeepsAtMostThreeAncestorsAndAnActionToTheHiddenPath() {
        val units = (0 until 100).map { unit("level-$it", if (it == 0) null else "level-${it - 1}") }
        show(ready(branch("one", ChartRead.Ready(chart("one", units)))))
        compose.onNodeWithTag("org-tree").performScrollToIndex(80)
        compose.onNodeWithTag("org-ancestors").assertExists()
        val actions = compose.onAllNodes(hasClickAction() and hasAnyAncestor(hasTestTag("org-ancestors")))
        actions.assertCountEquals(4)
        val before = actions[1].fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsProperties.Text].first().text
        actions[0].performClick()
        compose.waitForIdle()
        compose.onAllNodes(hasText(before) and hasAnyAncestor(hasTestTag("org-ancestors"))).assertCountEquals(0)
    }

    @Test fun memberReportingCyclesCannotChangeOrLoopTheUnitTree() {
        val members = listOf(
            ChartMember("alice", "Alice", ChartMemberKind.PERSON, "member", "App", "bob", emptyList(), null),
            ChartMember("bob", "Bob", ChartMemberKind.PERSON, "member", "App", "alice", emptyList(), null),
        )
        show(ready(branch("one", ChartRead.Ready(chart("one").copy(members = members)))))
        compose.onNodeWithText("Product").assertExists()
        compose.onNodeWithText("App").assertExists()
        compose.onNodeWithText("Alice").assertDoesNotExist()
        compose.onNodeWithText("Bob").assertDoesNotExist()
    }

}
