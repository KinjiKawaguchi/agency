package agency.android.organization.member

import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The page of a person or an agent: the kind, the units they are in, and what the protocol lets them do today. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MemberPageTest {
    @get:Rule val compose = createComposeRule()

    private fun show(member: String, isRootNode: Boolean? = false, via: String? = "Product", back: () -> Unit = {}, open: (String) -> Unit = {}) =
        compose.setContent { InboxTheme { MemberPage(memberChart(), member, via, isRootNode, back, open) } }

    @Test fun anAgentIsAnAgentInItsUnitThatDecidesNothingAndHoldsNoKey() {
        show("builder")
        compose.onNodeWithText("Builder").assertExists()
        compose.onNodeWithText("Agent").assertExists()
        compose.onNodeWithText("Where they are").assertExists()
        compose.onNodeWithText("App").assertExists()
        compose.onNodeWithText("Permissions").assertExists()
        compose.onNodeWithText("Decides: None").assertExists()
        compose.onNodeWithText("Signs: None (it holds no key)").assertExists()
        compose.onNodeWithText("Reads: Its own team").assertExists()
        compose.onNodeWithText("Main").assertDoesNotExist()
        compose.onAllNodesWithText("Org changes", substring = true).assertCountEquals(0)
    }

    @Test fun thePlacesOfAPersonSayMainAlsoAndHead() {
        show("alice")
        compose.onNodeWithText("Person").assertExists()
        compose.onNodeWithText("Main").assertExists()
        compose.onNodeWithText("Also · Head").assertExists()
    }

    @Test fun theRootKeyIsTheViewersOwnAndOnlyWhereTheNodeSaysItHoldsIt() {
        show("alice", isRootNode = true)
        compose.onNodeWithText("Decides: Requests addressed to them").assertExists()
        compose.onNodeWithText("Org changes: The root key (this node)").assertExists()
    }

    @Test fun aNodeThatDoesNotSayItHoldsTheRootKeyDrawsNoOrgChanges() {
        show("alice", isRootNode = null)
        compose.onNodeWithText("Decides: Requests addressed to them").assertExists()
        compose.onAllNodesWithText("Org changes", substring = true).assertCountEquals(0)
    }

    @Test fun anotherPersonHasNoOrgChangesEvenOnTheRootNode() {
        show("bob", isRootNode = true)
        compose.onNodeWithText("Decides: Requests addressed to them").assertExists()
        compose.onAllNodesWithText("Org changes", substring = true).assertCountEquals(0)
    }

    @Test fun aMemberTheChartDoesNotHaveSaysSoAndKeepsTheWayBack() {
        var back = 0
        show("nobody", back = { back++ })
        compose.onNodeWithText("No such participant").assertExists()
        compose.onNodeWithText("This participant is not in the org.").assertExists()
        compose.onNodeWithText("Where they are").assertDoesNotExist()
        compose.onNodeWithText("‹ Product").performClick()
        assertEquals(1, back)
    }

    @Test fun backNamesTheUnitItWasOpenedFromAndAUnitOpensItsPage() {
        var back = 0
        val opened = mutableListOf<String>()
        show("alice", back = { back++ }, open = { opened += it })
        compose.onNodeWithText("‹ Product").performClick()
        assertEquals(1, back)
        compose.onNodeWithText("App").performClick()
        assertEquals(listOf("App"), opened)
    }
}
