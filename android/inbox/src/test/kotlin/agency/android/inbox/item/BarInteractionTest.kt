package agency.android.inbox.item

import agency.android.inbox.InboxTheme
import agency.android.inbox.layout.InboxLayout
import androidx.compose.runtime.*
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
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
class BarInteractionTest {
    @get:Rule val compose = createComposeRule()

    @Test fun barFollowsVisibilityAndTheSheetEditsTheSameDraft() {
        val item = fixtureItem(40)
        var draft by mutableStateOf(ItemDraft(item.key))
        var responses = emptyList<ItemResponse>()
        var inputMode: InputModeManager? = null
        compose.setContent { InboxTheme {
            inputMode = LocalInputModeManager.current
            InboxItemScreen(item, draft, true, { draft = it }, { responses = responses + it }, {}, {}, {})
        } }
        compose.runOnIdle { checkNotNull(inputMode).requestInputMode(InputMode.Keyboard) }
        compose.onNodeWithTag("decide-bar").assertDoesNotExist()
        val scroll = compose.onNodeWithTag("item-scroll")
        scroll.performScrollToNode(hasTestTag("first-explanation"))
        compose.onNodeWithTag("bar-primary").assertTextContains("Decide or comment").performClick()
        compose.onNodeWithTag("decide-sheet").assertIsDisplayed()
        compose.onNodeWithText("Close").assertIsFocused()
        compose.onNodeWithTag("option:go").performClick()
        compose.onNodeWithTag("answer-text").performTextInput("A question about the release")
        compose.onNodeWithText("Close").performClick()
        compose.onNodeWithTag("decide-sheet").assertDoesNotExist()
        compose.onNodeWithTag("first-explanation").assertIsDisplayed()
        compose.onNodeWithTag("bar-primary").assertIsFocused()
        compose.onNodeWithTag("bar-primary").assertTextContains("Decide with “Release”")
        compose.onNodeWithTag("bar-comment").performClick()
        compose.onNodeWithTag("answer-text").assertTextContains("A question about the release")
        compose.onNodeWithText("Close").performClick()
        compose.onNodeWithTag("bar-comment").assertIsFocused().performClick()
        compose.onNodeWithTag("comment").performScrollTo().performClick()
        compose.runOnIdle { assertNull(responses.single().choice); assertEquals(draft.text, responses.single().text) }
        compose.onNodeWithTag("decide-sheet").assertDoesNotExist()
        compose.onNodeWithTag("bar-primary").performClick()
        compose.runOnIdle { assertEquals("go", responses.last().choice); assertEquals(2, responses.size) }
        scroll.performScrollToIndex(0)
        compose.onNodeWithTag("decide-bar").assertDoesNotExist()
        compose.onNodeWithTag("option:go").assertIsOn()
    }

    @Test fun questionsReplyFromTheBarWithoutACommentActionAndHonorHostReadiness() {
        val base = fixtureItem(40)
        val item = base.copy(request = base.request.copy(kind = "question"))
        var draft by mutableStateOf(ItemDraft(item.key))
        var canSend by mutableStateOf(false)
        var response: ItemResponse? = null
        compose.setContent { InboxTheme {
            InboxItemScreen(item, draft, canSend, { draft = it }, { response = it }, {}, {}, {})
        } }
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("first-explanation"))
        compose.onNodeWithTag("bar-primary").assertTextContains("Reply").performClick()
        compose.onNodeWithTag("answer-text").performTextInput("A written reply")
        compose.onNodeWithText("Close").performClick()
        compose.onNodeWithTag("bar-comment").assertDoesNotExist()
        compose.onNodeWithTag("bar-primary").assertIsNotEnabled().performClick()
        compose.runOnIdle { assertNull(response); canSend = true }
        compose.onNodeWithTag("bar-primary").performClick()
        compose.runOnIdle { val reply = checkNotNull(response); assertEquals("A written reply", reply.text); assertNull(reply.choice) }
    }

    @Test fun aChoiceTakenBackInTheSheetLeavesTheBarOpeningTheBoxAgain() {
        val item = fixtureItem(40)
        var draft by mutableStateOf(ItemDraft(item.key))
        compose.setContent { InboxTheme {
            InboxItemScreen(item, draft, true, { draft = it }, {}, {}, {}, {})
        } }
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("first-explanation"))
        compose.onNodeWithTag("bar-primary").assertTextContains("Decide or comment").performClick()
        compose.onNodeWithTag("option:go").performClick().assertIsOn()
        compose.onNodeWithTag("option:go").performClick().assertIsOff()
        compose.onNodeWithText("Close").performClick()
        compose.onNodeWithTag("bar-primary").assertTextContains("Decide or comment")
        compose.onNodeWithTag("bar-comment").assertDoesNotExist()
        compose.runOnIdle { assertNull(draft.choice) }
    }

    @Test fun unknownKindsOtherReadersAndTheTeamsTurnHaveNoBar() {
        val base = fixtureItem(40)
        var item by mutableStateOf(base.copy(isMine = false))
        compose.setContent { InboxTheme {
            InboxItemScreen(item, ItemDraft(item.key, choice = "go"), true, {}, { fail("No action is allowed") }, {}, {}, {})
        } }
        for (blocked in listOf(base.copy(isMine = false), base.copy(request = base.request.copy(kind = "future")),
            base.copy(request = base.request.copy(waiting = "team")))) {
            compose.runOnIdle { item = blocked }
            compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("first-explanation"))
            compose.onNodeWithTag("decide-bar").assertDoesNotExist()
        }
    }

    @OptIn(ExperimentalTestApi::class)
    @Test @Config(qualifiers = "en-w900dp-h1000dp-mdpi")
    fun wideModalClosesWithEscapeAndOnAThreeColumnResize() {
        val item = fixtureItem(40)
        var layout by mutableStateOf(InboxLayout.WIDE)
        var draft by mutableStateOf(ItemDraft(item.key))
        compose.setContent { InboxTheme {
            InboxItemScreen(item, draft, true, { draft = it }, {}, {}, {}, {}, layout = layout)
        } }
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("first-explanation"))
        compose.onNodeWithTag("bar-primary").performClick()
        compose.onNode(isDialog()).assertExists()
        compose.onNodeWithTag("decide-sheet").performKeyInput { pressKey(Key.Escape) }
        compose.onNodeWithTag("decide-sheet").assertDoesNotExist()
        compose.onNodeWithTag("bar-primary").performClick()
        compose.onNodeWithTag("option:go").performClick()
        compose.runOnIdle { layout = InboxLayout.THREE_COLUMNS }
        compose.onNodeWithTag("decide-sheet").assertDoesNotExist()
        compose.onNodeWithTag("option:go").assertIsOn()
        compose.onNodeWithTag("decide-bar").assertDoesNotExist()
    }
}
