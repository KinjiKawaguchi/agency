package agency.android.organization

import agency.android.client.organization.*
import agency.android.client.organization.convergence.*
import agency.android.client.reading.*
import agency.android.inbox.InboxTheme
import agency.android.organization.convergence.answer
import agency.android.organization.state.OrganizationBrowser
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The versions sit under each org's tree, for an org the node shows them for, and nowhere else (agency#4289). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
class OrganizationTreeConvergenceTest {
    @get:Rule val compose = createComposeRule()

    private fun branch(org: String) = OrganizationBranch(OrganizationRef(org, org.uppercase()), Reading.Complete(ChartRead.Ready(chart(org))))

    private fun show(convergence: ConvergenceReads?, vararg orgs: String) {
        compose.setContent { InboxTheme {
            OrganizationTreeScreen(Reading.Complete(orgs.map(::branch)), {}, null, convergence = convergence, reads = EmptyCoroutineContext)
        } }
    }

    @Test fun eachOrgGetsItsOwnSectionAskedForThatOrg() {
        val asked = mutableListOf<String>()
        show(ConvergenceReads { asked += it; ConvergenceRead.Ready(answer(it)) }, "acme", "lab")
        compose.onNodeWithTag("org-tree").performScrollToNode(hasTestTag("convergence-lab"))
        compose.onNodeWithTag("convergence-lab").assertExists()
        compose.onNodeWithTag("org-tree").performScrollToNode(hasTestTag("convergence-acme"))
        compose.onNodeWithTag("convergence-acme").assertExists()
        assertEquals(setOf("acme", "lab"), asked.toSet())
    }

    @Test fun theSectionComesAfterTheOrgsUnitsAndBeforeTheNextOrg() {
        val lines = treeLines(listOf(branch("acme"), branch("lab")), emptySet(), emptyMap(), hasConvergence = true)
        val keys = lines.map { it.key }
        assertEquals(listOf("acme:header", "acme:unit:Product", "acme:unit:App", "acme:convergence", "lab:header", "lab:unit:Product", "lab:unit:App", "lab:convergence"), keys)
    }

    @Test fun noSourceNoSectionAndAnOrgThatCouldNotBeReadHasNone() {
        assertTrue(treeLines(listOf(branch("acme")), emptySet(), emptyMap()).none { it is TreeLine.Convergence })
        val failed = OrganizationBranch(OrganizationRef("lab", "Lab"), Reading.Complete(ChartRead.Failed(agency.android.client.node.Failure.TRANSPORT)))
        assertTrue(treeLines(listOf(failed), emptySet(), emptyMap(), hasConvergence = true).none { it is TreeLine.Convergence })
        show(null, "acme")
        compose.onNodeWithTag("convergence-acme").assertDoesNotExist()
    }

    @Test fun anOrgThatIsFoldedKeepsItsSection() {
        val folded = setOf(TreePosition("acme", "Product"))
        assertTrue(treeLines(listOf(branch("acme")), folded, emptyMap(), hasConvergence = true).last() is TreeLine.Convergence)
    }

    @Test fun theBrowserCarriesThePagesConvergenceReadToTheTreeAndAFolderOfNoneDrawsNone() {
        val states = object : agency.android.client.organization.state.UnitStates {
            override fun view(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
            override fun activity(org: String, team: String, since: String) = agency.android.client.organization.state.UnitRead.Denied
        }
        val tree = Reading.Complete(listOf(branch("acme")))
        compose.setContent { InboxTheme {
            OrganizationBrowser(tree, {}, UnitPageReads(states, convergence = ConvergenceReads { ConvergenceRead.Ready(answer(it)) }), EmptyCoroutineContext)
        } }
        compose.onNodeWithTag("org-tree").performScrollToNode(hasTestTag("convergence-acme"))
        compose.onNodeWithTag("convergence-acme").assertExists()
    }

    @Test fun anOrgTheNodeDoesNotShowItForDrawsNothing() {
        show(ConvergenceReads { ConvergenceRead.Denied }, "acme")
        compose.onNodeWithTag("convergence-acme").assertDoesNotExist()
        compose.onNodeWithText("ACME").assertExists()
    }
}
