package agency.android.inbox.item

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
class ItemInteractionTest {
    @get:Rule val compose = createComposeRule()

    @Test fun choiceCommentAndTeamActionsUseTheCurrentDraft() {
        val item = fixtureItem()
        var draft by mutableStateOf(ItemDraft(item.key))
        var responses = emptyList<ItemResponse>()
        var teamOpened = false
        compose.setContent { InboxTheme {
            InboxItemScreen(item, draft, true, { draft = it }, { responses = responses + it }, {}, { teamOpened = true }, {})
        } }
        compose.onNodeWithContentDescription("Show only this team’s requests").performClick()
        compose.runOnIdle { assertTrue(teamOpened) }
        compose.onNodeWithTag("option:go").performClick().assertIsOn()
        compose.onNodeWithTag("answer-text").performScrollTo().performTextInput("Please check one detail.")
        compose.onNodeWithTag("comment").performScrollTo().performClick()
        compose.runOnIdle { assertNull(responses.single().choice); assertEquals(draft.text, responses.single().text) }
        compose.onNodeWithTag("decide").performScrollTo().performClick()
        compose.runOnIdle { assertEquals("go", responses.last().choice); assertEquals(2, responses.size) }
    }

    @Test fun pressingTheChosenOptionAgainClearsItAndDecideIsDisabledAgain() {
        val item = fixtureItem()
        var draft by mutableStateOf(ItemDraft(item.key))
        compose.setContent { InboxTheme {
            InboxItemScreen(item, draft, true, { draft = it }, {}, {}, {}, {})
        } }
        compose.onNodeWithTag("option:go").assertIsToggleable().assertIsOff()
        compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled()
        compose.onNodeWithTag("option:go").performScrollTo().performClick().assertIsOn()
        compose.onNodeWithTag("decide").performScrollTo().assertIsEnabled()
        compose.onNodeWithTag("option:go").performScrollTo().performClick().assertIsOff()
        compose.onNodeWithTag("option:wait").assertIsOff()
        compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled()
        compose.runOnIdle { assertNull(draft.choice) }
    }

    @Test fun pressingAnotherOptionMovesTheChoiceAndKeepsTheWords() {
        val item = fixtureItem()
        var draft by mutableStateOf(ItemDraft(item.key, text = "A note"))
        compose.setContent { InboxTheme {
            InboxItemScreen(item, draft, true, { draft = it }, {}, {}, {}, {})
        } }
        compose.onNodeWithTag("option:go").performScrollTo().performClick().assertIsOn()
        compose.onNodeWithTag("option:wait").performScrollTo().performClick().assertIsOn()
        compose.onNodeWithTag("option:go").assertIsOff()
        compose.onNodeWithTag("option:wait").performClick().assertIsOff()
        compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled()
        compose.runOnIdle { assertNull(draft.choice); assertEquals("A note", draft.text) }
    }

    @Test fun longFeedFoldsAndJumpsToTheFirstExplanation() {
        val item = fixtureItem(40)
        compose.setContent { InboxTheme { InboxItemScreen(item, ItemDraft(item.key), true, {}, {}, {}, {}, {}) } }
        val scroll = compose.onNodeWithTag("item-scroll")
        scroll.performScrollToNode(hasTestTag("post:40"))
        compose.onNodeWithText("Reply 40").assertIsDisplayed()
        scroll.performScrollToNode(hasTestTag("fold-posts"))
        compose.onNodeWithText("Show 34 older").performClick()
        scroll.performScrollToNode(hasTestTag("post:1"))
        compose.onNodeWithText("Reply 1").assertIsDisplayed()
        scroll.performScrollToNode(hasTestTag("fold-posts"))
        compose.onNodeWithText("Fold the older posts").performClick()
        compose.onNodeWithTag("post:1").assertDoesNotExist()
        scroll.performScrollToNode(hasTestTag("jump-to-first"))
        compose.onNodeWithTag("jump-to-first").performClick()
        compose.onNodeWithTag("first-explanation").assertIsDisplayed()
        compose.onNodeWithText("First explanation").assertIsDisplayed()
    }

    @Test fun documentAndReadingPositionResetOnAnotherRequest() {
        var item by mutableStateOf(fixtureItem(7))
        val oldDraft = ItemDraft(item.key, choice = "go", text = "Keep with the first request")
        compose.setContent { InboxTheme { InboxItemScreen(item, oldDraft, true, {}, {}, {}, {}, {}) } }
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("read-document"))
        compose.onNodeWithTag("document").assertDoesNotExist()
        compose.onNodeWithTag("read-document").performClick()
        compose.onNodeWithTag("document").assertExists()
        compose.runOnIdle { item = item.copy(key = item.key.copy(request = "r-2"), request = item.request.copy(title = "Another request")) }
        compose.onNodeWithText("Another request").assertIsDisplayed()
        compose.onNodeWithTag("option:go").assertIsOff()
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("read-document"))
        compose.onNodeWithTag("document").assertDoesNotExist()
    }

    @Test fun hostReadinessAndUnknownKindsBlockActionsButKeepContentReadable() {
        var item by mutableStateOf(fixtureItem())
        val draft = ItemDraft(item.key, choice = "go", text = "A note")
        compose.setContent { InboxTheme {
            InboxItemScreen(item, draft, false, {}, { fail("No response may leave this screen") }, {}, {}, {})
        } }
        compose.onNodeWithTag("option:go").assertIsEnabled()
        compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled()
        compose.onNodeWithTag("comment").performScrollTo().assertIsNotEnabled()
        compose.runOnIdle { item = item.copy(request = item.request.copy(kind = "future")) }
        compose.onNodeWithTag("item-scroll").performScrollToIndex(0)
        compose.onNodeWithTag("option:go").assertIsNotEnabled()
        compose.onNodeWithTag("answer-text").assertIsNotEnabled()
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("first-explanation"))
        compose.onNodeWithText("First explanation").assertIsDisplayed()
    }

    @Test fun failedReplicaRefreshStaysVisibleOnTheItemAndCanBeReadAgain() {
        val replica = fixtureReplicaItem()
        val item = replica.copy(source = replica.source.copy(error = "team node unavailable"))
        var retried = false
        compose.setContent { InboxTheme {
            InboxItemScreen(item, ItemDraft(item.key), false, {}, {}, {}, {}, { retried = true })
        } }
        compose.onNodeWithText("Showing a copy of this team", substring = true).assertIsDisplayed()
        compose.onNodeWithText("Read again").performClick()
        compose.runOnIdle { assertTrue(retried) }
    }

}
