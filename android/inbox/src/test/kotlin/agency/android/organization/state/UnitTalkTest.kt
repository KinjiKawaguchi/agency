package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import agency.android.client.talk.ConversationKey
import agency.android.client.talk.TalkableAgent
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import kotlinx.coroutines.CoroutineDispatcher
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitTalkTest {
    @get:Rule val compose = createComposeRule()
    private val reviewer = TalkableAgent("acme", "App", "App", "reviewer", "Reviewer", false, orgAgent = "a")

    @Test fun `an agent the node lists for talking has a link that opens its conversation`() {
        var opened: ConversationKey? = null
        var targets by mutableStateOf<TalkTargetsRead>(Reading.Loading)
        compose.setContent { InboxTheme {
            UnitStatePanel(chart(), "Product", emptyMap(), emptyMap(), UnitTalkLinks(targets) { opened = it })
        } }
        compose.onNodeWithText("Reviewer").assertExists()
        compose.onNodeWithContentDescription("Talk to Reviewer").assertDoesNotExist()

        compose.runOnIdle { targets = Reading.Unreadable(listOf(Failure("not read"))) }
        compose.onNodeWithContentDescription("Talk to Reviewer").assertDoesNotExist()

        compose.runOnIdle { targets = Reading.Complete(listOf(reviewer, reviewer.copy(org = "other", talkWith = "w", orgAgent = "b"))) }
        // The speech-bubble icon alone: no word on the screen, the word and the agent's name as its name, and a target of 44 dp.
        compose.onAllNodesWithText("Talk to", substring = true).assertCountEquals(0)
        compose.onNodeWithContentDescription("Talk to Reviewer").assertHasClickAction().assertWidthIsAtLeast(44.dp).assertHeightIsAtLeast(44.dp)
        compose.onNodeWithContentDescription("Talk to Reviewer").performClick()
        assertEquals(reviewer.key, opened)
        compose.onNodeWithText("Writer").assertExists()
        compose.onAllNodesWithContentDescription("Talk to", substring = true).assertCountEquals(1)
    }

    @Test fun `the browser reads the agents to talk to once and draws no link when the read fails`() {
        var reads = 0
        var talk by mutableStateOf(OrganizationTalk({ reads++; listOf(reviewer) }, {}))
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(States), EmptyCoroutineContext, talk) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithContentDescription("Talk to Reviewer").assertExists()
        compose.runOnIdle { assertEquals(1, reads) }

        compose.runOnIdle { talk = OrganizationTalk({ error("private diagnostic") }, {}) }
        compose.onNodeWithContentDescription("Talk to Reviewer").assertDoesNotExist()
        compose.onNodeWithText("Reviewer").assertExists()
    }

    @Test fun `a new session draws no link of the one before it while its list is read`() {
        val held = HeldReads()
        var talk by mutableStateOf(OrganizationTalk({ listOf(reviewer) }, {}))
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(States), held, talk) } }
        compose.onNodeWithText("Product").performClick()
        compose.runOnIdle { held.runAll() }
        compose.onNodeWithContentDescription("Talk to Reviewer").assertExists()

        compose.runOnIdle { talk = OrganizationTalk({ listOf(reviewer.copy(label = "Reviewer B")) }, {}) }
        compose.onNodeWithContentDescription("Talk to Reviewer").assertDoesNotExist()
        compose.onNodeWithContentDescription("Talk to Reviewer B").assertDoesNotExist()
        compose.runOnIdle { held.runAll() }
        compose.onNodeWithContentDescription("Talk to Reviewer B").assertExists()
    }

    @Test fun `the page of an agent the node lists for talking has the link beside its name`() {
        var opened: ConversationKey? = null
        val talk = OrganizationTalk({ listOf(reviewer) }) { opened = it }
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(States), EmptyCoroutineContext, talk) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithText("Reviewer").performClick()

        compose.onNodeWithTag("member-page").assertExists()
        compose.onNodeWithContentDescription("Talk to Reviewer").assertHasClickAction().assertWidthIsAtLeast(44.dp).performClick()
        assertEquals(reviewer.key, opened)
    }

    @Test fun `the page of an agent the node does not list has no link`() {
        val talk = OrganizationTalk({ listOf(reviewer) }, {})
        compose.setContent { InboxTheme { OrganizationBrowser(ready(), {}, UnitPageReads(States), EmptyCoroutineContext, talk) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNodeWithText("Writer").performClick()

        compose.onNodeWithTag("member-page").assertExists()
        compose.onAllNodesWithContentDescription("Talk to", substring = true).assertCountEquals(0)
    }

    /** Runs the reads only when the test says so, so that a read can be held without waiting on a clock. */
    private class HeldReads : CoroutineDispatcher() {
        private val queued = ArrayDeque<Runnable>()
        override fun dispatch(context: CoroutineContext, block: Runnable) { queued.addLast(block) }
        fun runAll() { while (queued.isNotEmpty()) queued.removeFirst().run() }
    }

    private fun chart() = agency.android.organization.chart().copy(
        units = listOf(unit("Product"), unit("App", "Product").copy(team = ChartTeam("node"))),
        members = listOf(member("a", "Reviewer"), member("b", "Writer")),
    )
    private fun member(id: String, label: String) = ChartMember(id, label, ChartMemberKind.AGENT, null, "App", null, emptyList(), "App")
    private fun ready() = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"), Reading.Complete(ChartRead.Ready(chart())))))
    private object States : UnitStates {
        override fun view(org: String, team: String) = teamViewOf(agents = { UnitRead.Ready(emptyList()) })
        override fun activity(org: String, team: String, since: String) = UnitRead.Ready(UnitPageTest.emptyPage)
    }
}
