package agency.android.organization.plugins

import agency.android.client.reading.Reading
import agency.android.client.organization.*
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationBranch
import agency.android.organization.OrganizationTreeScreen
import agency.android.organization.chart
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The amber 「!」 beside a unit of the org tree: exactly the units the node says to mark, in the org they were read for. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class TreeMarksTest {
    @get:Rule val compose = createComposeRule()

    /** Two orgs that each have a unit with the id `Dev`, named by their org so that a row can be told. */
    private fun branch(id: String) = OrganizationBranch(OrganizationRef(id, id), Reading.Complete(ChartRead.Ready(chart(id).copy(
        units = listOf(ChartUnit("Dev", "Dev of $id", null, null, null, ChartHolds(0, 0), null, null, emptyList()))))))

    private fun show(marks: Map<String, Set<String>>) = compose.setContent {
        InboxTheme { OrganizationTreeScreen(Reading.Complete(listOf(branch("one"), branch("two"))), {}, { _, _ -> }, marks = marks) }
    }

    private fun top(node: SemanticsNodeInteraction) = node.fetchSemanticsNode().boundsInRoot.top

    @Test fun aMarkedUnitHasTheMarkOnItsOwnRowAndItsNameSaysWhatItIs() {
        show(mapOf("one" to setOf("Dev")))
        compose.onAllNodesWithTag("tree-mark-Dev", useUnmergedTree = true).assertCountEquals(1)
        compose.onNodeWithTag("tree-mark-Dev", useUnmergedTree = true).assertContentDescriptionEquals("A rule is not kept")
        assertEquals(top(compose.onNodeWithText("Dev of one", useUnmergedTree = true)), top(compose.onNodeWithTag("tree-mark-Dev", useUnmergedTree = true)), 8f)
    }

    @Test fun theSameUnitIdInAnotherOrgIsNotMarkedByTheMarkOfTheFirst() {
        show(mapOf("two" to setOf("Dev")))
        compose.onAllNodesWithTag("tree-mark-Dev", useUnmergedTree = true).assertCountEquals(1)
        assertEquals(top(compose.onNodeWithText("Dev of two", useUnmergedTree = true)), top(compose.onNodeWithTag("tree-mark-Dev", useUnmergedTree = true)), 8f)
    }

    @Test fun aUnitInBothOrgsIsMarkedInBothWhenTheNodeSaysSoOfBoth() {
        show(mapOf("one" to setOf("Dev"), "two" to setOf("Dev")))
        compose.onAllNodesWithTag("tree-mark-Dev", useUnmergedTree = true).assertCountEquals(2)
    }

    @Test fun nothingIsMarkedWithNoMarksAndAUnitTheTreeDoesNotHaveOrAnOrgItDoesNotHaveDrawsNothing() {
        show(mapOf("one" to setOf("Gone"), "elsewhere" to setOf("Dev")))
        compose.onAllNodesWithTag("tree-mark-Dev", useUnmergedTree = true).assertCountEquals(0)
        compose.onAllNodesWithTag("tree-mark-Gone", useUnmergedTree = true).assertCountEquals(0)
        compose.onNodeWithText("Dev of one", useUnmergedTree = true).assertExists()
    }
}
