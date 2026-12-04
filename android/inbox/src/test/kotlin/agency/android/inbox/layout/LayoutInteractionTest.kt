package agency.android.inbox.layout

import agency.android.client.reading.Reading

import agency.android.inbox.*
import agency.android.inbox.item.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w1600dp-h1000dp-mdpi")
class LayoutInteractionTest {
    @get:Rule val compose = createComposeRule()

    @Test fun availableWidthSelectsPanesAndKeepsTheDraft() {
        var width by mutableStateOf(719.dp)
        var selected by mutableStateOf(false)
        var ui by mutableStateOf(InboxListState())
        val item = fixtureItem(40)
        var draft by mutableStateOf(ItemDraft(item.key))
        compose.setContent { InboxTheme {
            InboxLayoutScreen(selected, list = { layout ->
                InboxScreen(Reading.Complete(fixtureInbox()), ui, { ui = it }, {}, { selected = true }, showExcerpt = layout.isSplit)
            }, item = { layout ->
                InboxItemScreen(item, draft, true, { draft = it }, {}, { selected = false }, {}, {}, layout = layout)
            }, modifier = Modifier.width(width))
        } }
        compose.onNodeWithTag("inbox-item-pane").assertDoesNotExist()
        compose.onNodeWithText("Make a key?").performClick()
        compose.onNodeWithTag("inbox-list-pane").assertDoesNotExist()
        compose.onNodeWithTag("option:go").performClick()
        compose.onNodeWithTag("answer-text").performTextInput("Keep this draft")
        compose.runOnIdle { width = 720.dp }
        compose.onNodeWithTag("inbox-list-pane").assertWidthIsEqualTo(340.dp)
        compose.onNodeWithText("‹  Inbox").assertDoesNotExist()
        compose.onNodeWithTag("option:go").assertIsSelected()
        compose.runOnIdle { width = 1400.dp }
        compose.onNodeWithTag("inbox-list-pane").assertWidthIsEqualTo(360.dp)
        compose.onNodeWithTag("decision-column").assertWidthIsEqualTo(390.dp)
        compose.onNodeWithTag("answer-text").assertTextContains("Keep this draft")
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("jump-to-first"))
        compose.onNodeWithTag("jump-to-first").performClick()
        compose.onNodeWithTag("first-explanation").assertIsDisplayed()
        compose.onNodeWithTag("decide").assertIsDisplayed()
        compose.onNodeWithTag("decide-bar").assertDoesNotExist()
        compose.runOnIdle { width = 719.dp }
        compose.onNodeWithTag("inbox-list-pane").assertDoesNotExist()
        compose.onNodeWithTag("item-scroll").performScrollToIndex(0)
        compose.onNodeWithTag("option:go").assertIsSelected()
        compose.onNodeWithText("‹  Inbox").performClick()
        compose.onNodeWithTag("inbox-item-pane").assertDoesNotExist()
        compose.onNodeWithText("Make a key?").assertIsDisplayed()
    }

    @Test fun scrollingPostsLeavesListControlsAndTheBarAgainstNavigation() {
        val item = fixtureItem(40)
        var ui by mutableStateOf(InboxListState())
        compose.setContent { InboxTheme {
            InboxLayoutScreen(true, list = { layout ->
                InboxScreen(Reading.Complete(fixtureInbox()), ui, { ui = it }, {}, {}, showExcerpt = layout.isSplit)
            }, item = { layout ->
                InboxItemScreen(item, ItemDraft(item.key), true, {}, {}, {}, {}, {}, layout = layout)
            }, modifier = Modifier.width(1000.dp), navigationBar = {
                Spacer(Modifier.fillMaxWidth().height(56.dp).testTag("host-navigation"))
            })
        } }
        val listBefore = compose.onNodeWithText("Make a key?").fetchSemanticsNode().boundsInRoot
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("first-explanation"))
        compose.onNodeWithTag("decide-bar").assertIsDisplayed()
        compose.onNodeWithText("Inbox", substring = false).assertIsDisplayed()
        assertEquals(listBefore, compose.onNodeWithText("Make a key?").fetchSemanticsNode().boundsInRoot)
        val bar = compose.onNodeWithTag("decide-bar").fetchSemanticsNode().boundsInRoot
        val navigation = compose.onNodeWithTag("host-navigation").fetchSemanticsNode().boundsInRoot
        assertEquals(navigation.top, bar.bottom, 1f)
        assertTrue(bar.left >= 340f)
    }

    @Test fun anEmptySelectionDoesNotInventAnItemOrADeviceState() {
        compose.setContent { InboxTheme {
            InboxLayoutScreen(false, list = { InboxScreen(Reading.Loading, InboxListState(), {}, {}, {}) },
                item = { error("There is no selection") }, modifier = Modifier.width(720.dp))
        } }
        compose.onNodeWithText("Open a request from the list.").assertIsDisplayed()
        compose.onNodeWithTag("decide-box").assertDoesNotExist()
        compose.onNodeWithTag("decide-bar").assertDoesNotExist()
        compose.onNodeWithContentDescription("Reading the requests.").assertIsDisplayed()
    }

    @Test fun returningToALongPhoneListKeepsItsPositionAndPinnedControls() {
        val source = fixtureInbox()
        val team = source.teams.single()
        val requests = List(30) { index -> team.view.requests.first().copy(id = "r-$index", title = "Request $index") }
        val snapshot = source.copy(teams = listOf(team.copy(view = team.view.copy(requests = requests), mine = requests.map { it.id })))
        val item = fixtureItem()
        var selected by mutableStateOf(false)
        var ui by mutableStateOf(InboxListState())
        compose.setContent { InboxTheme {
            InboxLayoutScreen(selected, list = { layout ->
                InboxScreen(Reading.Complete(snapshot), ui, { ui = it }, {}, { selected = true }, showExcerpt = layout.isSplit)
            }, item = { layout ->
                InboxItemScreen(item, ItemDraft(item.key), true, {}, {}, { selected = false }, {}, {}, layout = layout)
            }, modifier = Modifier.width(390.dp))
        } }
        val header = compose.onNodeWithText("Inbox").fetchSemanticsNode().boundsInRoot
        compose.onNodeWithTag("inbox-list-scroll").performScrollToNode(hasText("Request 20"))
        assertEquals(header, compose.onNodeWithText("Inbox").fetchSemanticsNode().boundsInRoot)
        compose.onNode(hasSetTextAction()).assertIsDisplayed()
        compose.onNodeWithText("Request 20").performClick()
        compose.onNodeWithText("‹  Inbox").performClick()
        compose.onNodeWithText("Request 20").assertIsDisplayed()
    }
}
