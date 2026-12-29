package agency.android.talk

import agency.android.client.talk.*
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
class TalkListScreenTest {
    @get:Rule val compose = createComposeRule()
    private val alice = TalkableAgent("acme", "app", "App", "alice", "Alice", true,
        state = "working", unread = 4, last = LastEntry("2026-01-01T00:00:00Z", "reply", "A reply"))
    private val base = ConversationList(listOf(alice), emptyList())
    private fun ready(answer: ConversationList = base) = TalkListState(canSearch = true, canReadMarks = true,
        base = talkListReading(base), answer = talkListReading(answer))
    private fun show(state: TalkListState, retry: () -> Unit = {}, open: (ConversationKey) -> Unit = {}) {
        compose.setContent { InboxTheme { TalkListScreen(state, {}, retry, open) } }
    }

    @Test fun `first read shows skeleton without counts or an empty claim`() {
        show(TalkListState(canSearch = true))
        compose.onNodeWithTag("talk-skeleton").assertExists()
        compose.onNodeWithText("Agents").assertExists()
        compose.onNodeWithText("0").assertDoesNotExist()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("empty")).assertDoesNotExist()
        compose.onNodeWithContentDescription("Search").assertIsNotEnabled()
    }

    @Test fun `guests see no talk and unsupported nodes see only their notice`() {
        var state by mutableStateOf(TalkListState(access = TalkAccess.HIDDEN))
        compose.setContent { InboxTheme { TalkListScreen(state, {}, {}, {}) } }
        compose.onNodeWithText("Agents").assertDoesNotExist()
        compose.runOnIdle { state = state.copy(access = TalkAccess.UNAVAILABLE) }
        compose.onNodeWithText("This node does not offer conversations with agents.").assertExists()
        compose.onNodeWithContentDescription("Filter").assertDoesNotExist()
        compose.onNodeWithTag("talk-skeleton").assertDoesNotExist()
    }

    @Test fun `missing search capability hides search but keeps known list counts`() {
        show(ready().copy(canSearch = false))
        compose.onNodeWithContentDescription("Search").assertDoesNotExist()
        compose.onNodeWithContentDescription("1 agent").assertExists()
        compose.onNodeWithContentDescription("1 conversation is waiting for a reply").assertExists()
    }

    @Test fun `missing unread capability hides supplied counts`() {
        show(ready().copy(canReadMarks = false))
        compose.onAllNodesWithContentDescription("4 new replies").assertCountEquals(0)
        compose.onNodeWithText("Alice").assertExists()
    }

    @Test fun `absent unread values do not become zero or a complete unread total`() {
        val other = alice.copy(talkWith = "bob", label = "Bob", unread = null)
        val partial = ConversationList(listOf(alice, other), emptyList())
        show(ready(partial).copy(base = talkListReading(partial)))
        compose.onAllNodesWithContentDescription("4 new replies").assertCountEquals(1)
        compose.onNodeWithText("0").assertDoesNotExist()
    }

    @Test fun `searching and failure keep rows while no match waits for success`() {
        var state by mutableStateOf(ready().copy(query = "needle", asking = "needle"))
        compose.setContent { InboxTheme { TalkListScreen(state, {}, {}, {}) } }
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithContentDescription("Searching…").assertExists()
        compose.onNodeWithText("No agent matches.").assertDoesNotExist()
        compose.runOnIdle { state = state.copy(asking = null, problem = TalkProblem.UNREACHABLE) }
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithText("The search could not be run.").assertExists()
        compose.onNodeWithText("No agent matches.").assertDoesNotExist()
        compose.runOnIdle { state = state.copy(answer = talkListReading(ConversationList(emptyList(), emptyList())), problem = null) }
        compose.onNodeWithText("No agent matches.").assertExists()
    }

    @Test fun `an unread team is named and never called empty`() {
        show(ready(ConversationList(emptyList(), listOf(UnreadTeam("acme", "site")))))
        compose.onNodeWithText("acme / site").assertExists()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("empty")).assertDoesNotExist()
    }

    @Test fun `a list missing a team draws its rows without counts or an empty line`() {
        val partial = ConversationList(listOf(alice), listOf(UnreadTeam("acme", "site")))
        show(ready(partial).copy(base = talkListReading(partial)))
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithText("acme / site").assertExists()
        compose.onNodeWithContentDescription("1 agent").assertDoesNotExist()
        compose.onNodeWithContentDescription("1 conversation is waiting for a reply").assertDoesNotExist()
        // The row's own number stays (the node gave it for that conversation); the head's total of the list does not.
        compose.onAllNodesWithContentDescription("4 new replies").assertCountEquals(1)
    }

    @Test fun `a first read that failed shows its failure and no empty line`() {
        show(TalkListState(canSearch = true, answer = agency.android.client.reading.Reading.Unreadable(
            listOf(agency.android.client.reading.Failure("OTHER"))), problem = TalkProblem.OTHER))
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("empty")).assertDoesNotExist()
        compose.onNodeWithTag("talk-skeleton").assertDoesNotExist()
    }

    @Test fun `opening a hit passes its actual team key and shows the authored text`() {
        var opened: ConversationKey? = null
        val hit = alice.copy(hit = SearchHit("r-2", "2026-01-01T00:00:00Z", "reply", "<b>Owner words</b>"))
        show(ready(ConversationList(listOf(hit), emptyList())).copy(query = "Owner"), open = { opened = it })
        compose.onNodeWithText("<b>Owner words</b>").assertExists()
        compose.onNodeWithText("Alice").performClick()
        assertEquals(alice.key, opened)
    }

    @Test fun `held snippets do not expose supplied text and unknown state stays unknown`() {
        show(ready(ConversationList(listOf(alice.copy(state = null, last = LastEntry("now", "held", "never shown"))), emptyList())))
        compose.onNodeWithText("never shown").assertDoesNotExist()
        compose.onNodeWithContentDescription("Idle").assertDoesNotExist()
        compose.onNodeWithText(TalkWords.forLanguage("en").text("held")).assertExists()
    }

    @Test fun `team filters distinguish equal team names in different orgs`() {
        val other = alice.copy(org = "example", label = "Bob")
        val answer = ConversationList(listOf(alice, other), emptyList())
        show(ready(answer).copy(base = talkListReading(answer)))
        compose.onNodeWithContentDescription("Filter").performClick()
        compose.onAllNodesWithText("acme / App")[0].performClick()
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithText("Bob").assertDoesNotExist()
        compose.onNodeWithContentDescription("Filter").performClick()
        compose.onNodeWithContentDescription("Remove the team filter acme / App").performClick()
        compose.onNodeWithText("Bob").assertExists()
    }

    @Test fun `retry is an enabled word button after a failed read`() {
        var retries = 0
        show(ready().copy(problem = TalkProblem.OTHER), retry = { retries++ })
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        compose.onNodeWithText("The search could not be run.").assertDoesNotExist()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, retries)
    }
    @Test fun `an empty prior search cannot claim no match while a new query is pending or failed`() {
        var state by mutableStateOf(ready(ConversationList(emptyList(), emptyList())).copy(query = "next", asking = "next"))
        compose.setContent { InboxTheme { TalkListScreen(state, {}, {}, {}) } }
        compose.onNodeWithText("No agent matches.").assertDoesNotExist()
        compose.runOnIdle { state = state.copy(asking = null, problem = TalkProblem.REFUSED) }
        compose.onNodeWithText("No agent matches.").assertDoesNotExist()
        compose.onNodeWithText("The search could not be run.").assertExists()
    }

    @Test fun `only a complete successful empty list shows empty`() {
        val empty = ConversationList(emptyList(), emptyList())
        show(ready(empty).copy(base = talkListReading(empty)))
        compose.onNodeWithText(TalkWords.forLanguage("en").text("empty")).assertExists()
        compose.onNodeWithContentDescription("0 agents").assertExists()
    }

    @Test fun `a held hit cannot expose supplied words`() {
        val agent = alice.copy(hit = SearchHit("held", "now", "held", "never shown"))
        show(ready(ConversationList(listOf(agent), emptyList())).copy(query = "needle"))
        compose.onNodeWithText("never shown").assertDoesNotExist()
        compose.onNodeWithText("A reply").assertExists()
    }

    @Test fun `search control opens the field and clearing removes its query`() {
        var state by mutableStateOf(ready())
        compose.setContent { InboxTheme { TalkListScreen(state, { state = state.copy(query = it) }, {}, {}) } }
        compose.onNode(hasSetTextAction()).assertDoesNotExist()
        compose.onNodeWithContentDescription("Search").performClick()
        compose.onNode(hasSetTextAction()).performTextInput("a message")
        compose.runOnIdle { assertEquals("a message", state.query) }
        compose.onNodeWithContentDescription("Remove the search a message").performClick()
        compose.onNode(hasSetTextAction()).assertDoesNotExist()
        compose.runOnIdle { assertEquals("", state.query) }
    }

    @Test fun `pulling the list down reads it again, and the head stays where it is`() {
        var retries = 0
        show(ready(), retry = { retries++ })
        val head = compose.onNodeWithText("Agents").fetchSemanticsNode().boundsInRoot
        compose.onNodeWithTag("pull-to-read-again").performTouchInput { swipeDown() }
        compose.waitForIdle()
        assertEquals(1, retries)
        assertEquals(head, compose.onNodeWithText("Agents").fetchSemanticsNode().boundsInRoot)
    }

    @Test fun `a home node that could not be reached is said in the host's words, above the rows that stay`() {
        compose.setContent { InboxTheme {
            TalkListScreen(ready().copy(problem = TalkProblem.UNREACHABLE), {}, {}, {}, unreachable = "The home node could not be read.")
        } }
        compose.onNodeWithText("The home node could not be read.").assertExists()
        compose.onNodeWithText("This page could not be loaded.").assertDoesNotExist()
        compose.onNodeWithText("Alice").assertExists()
    }

    @Test fun `every search failure has one fixed sentence and a worded retry`() {
        var state by mutableStateOf(ready().copy(query = "needle", problem = TalkProblem.OTHER))
        var retries = 0
        compose.setContent { InboxTheme { TalkListScreen(state, {}, { retries++ }, {}) } }
        for (problem in TalkProblem.entries) {
            compose.runOnIdle { state = state.copy(problem = problem) }
            compose.onAllNodesWithText("The search could not be run.").assertCountEquals(1)
            compose.onNodeWithText("Alice").assertExists()
            compose.onNodeWithText("Read again").performClick()
        }
        assertEquals(3, retries)
    }

    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun `Japanese search failure uses the fixed sentence and retry while keeping rows`() {
        show(ready().copy(query = "needle", problem = TalkProblem.REFUSED))
        compose.onAllNodesWithText("検索できませんでした。").assertCountEquals(1)
        compose.onNodeWithText("もう一度読み込む").assertIsEnabled()
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithContentDescription("検索").performClick()
        compose.onNodeWithText("名前、チーム、メッセージ").assertExists()
    }

}
