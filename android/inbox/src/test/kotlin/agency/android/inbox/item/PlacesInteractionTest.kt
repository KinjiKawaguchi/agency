package agency.android.inbox.item

import agency.android.client.inbox.Post
import agency.android.client.inbox.places.Place
import agency.android.inbox.InboxTheme
import agency.android.inbox.InboxWords
import agency.android.inbox.item.explanation.page.PageNews
import agency.android.inbox.item.explanation.page.PageNewsWord
import agency.android.inbox.item.places.PageReport
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Comments on a page's places and the page's recommendation (docs/protocol.md, "Places and the page's recommendation", "Comments"), as the item screen offers and reads them. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PlacesInteractionTest {
    @get:Rule val compose = createComposeRule()
    private val words = InboxWords.forLanguage("en")
    private val item = fixtureItem()
    private val costs = Place("costs", "What it costs")
    private val listed = PageReport()
        .after(PageNews(PageNewsWord.PLACES, """[{"id":"costs","heading":"What it costs"},{"id":"plan","heading":"The plan"}]"""))

    private fun showBox(draft: MutableState<ItemDraft>, report: PageReport, sent: MutableList<ItemResponse> = mutableListOf()) {
        compose.setContent { InboxTheme {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                ItemDecideBox(item, draft.value, true, words, { draft.value = it }, { sent += it }, report)
            }
        } }
    }

    @Test fun aCommentAboutAChosenPlaceSendsTheLineFirstInItsText() {
        val draft = mutableStateOf(ItemDraft(item.key, text = "Too high?"))
        val sent = mutableListOf<ItemResponse>()
        showBox(draft, listed, sent)
        compose.onNodeWithTag("place-picker").performScrollTo().assertTextContains("The whole request").performClick()
        compose.onNodeWithTag("place:costs").performClick()
        compose.onNodeWithTag("place-picker").assertTextContains("What it costs")
        compose.onNodeWithTag("comment").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(listOf("[place #costs: What it costs]\nToo high?"), sent.map { it.text }) }
        compose.onNodeWithTag("place-picker").performScrollTo().performClick()
        compose.onNodeWithTag("place:whole").performClick()
        compose.runOnIdle { assertNull(draft.value.place) }
    }

    @Test fun withoutTheRelaysListThereIsNoChoiceOfPlace() {
        showBox(mutableStateOf(ItemDraft(item.key, text = "Words")), PageReport())
        compose.onNodeWithTag("place-picker").assertDoesNotExist()
    }

    @Test fun thePlaceLineCountsInTheLimitOfAComment() {
        val words = "a".repeat(4000)
        assertEquals(0, ItemDraft(item.key, text = words).charactersOver)
        assertEquals("[place #costs: What it costs]\n".length, ItemDraft(item.key, text = words, place = costs).charactersOver)
        assertNull(item.response(ItemDraft(item.key, text = words, place = costs), commentOnly = true))
    }

    @Test fun thePagesRecommendationIsToldAsThePagesAndPicksNothing() {
        val draft = mutableStateOf(ItemDraft(item.key))
        showBox(draft, listed.after(PageNews(PageNewsWord.RECOMMENDS, "wait")))
        compose.onNodeWithTag("page-recommends").assertTextContains("page recommends “Wait”", substring = true).assertTextContains("It decides nothing", substring = true)
        compose.onNodeWithTag("page-recommends:wait", useUnmergedTree = true).assertExists()
        compose.onNodeWithTag("page-recommends:go", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithTag("option:wait").assertIsOff()
        compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled()
        compose.runOnIdle { assertNull(draft.value.choice) }
    }

    @Test fun aRecommendationThatIsNoOptionsKeyIsNotShown() {
        showBox(mutableStateOf(ItemDraft(item.key)), PageReport().after(PageNews(PageNewsWord.RECOMMENDS, "Wait")))
        compose.onNodeWithTag("page-recommends").assertDoesNotExist()
        compose.onAllNodesWithText("The page recommends").assertCountEquals(0)
    }

    @Test fun aThreadMessageAboutAPlaceShowsTheHeadingAboveItsWordsAndIsListedWithItsPlace() {
        val thread = listOf(
            Post("lead", "[place #costs: What it costs]\nToo high?", "2026-12-01T00:00:00Z"),
            Post("lead", "Plain words", "2026-12-01T00:01:00Z"),
            Post("lead", "[place #gone: An old section]\nStill true?", "2026-12-01T00:02:00Z"),
        )
        val threaded = item.copy(request = item.request.copy(thread = thread))
        compose.setContent { InboxTheme { ItemContent(threaded, ItemDraft(threaded.key), true, {}, {}, null, {}, {}, report = listed) } }
        compose.onNodeWithTag("item-scroll").performScrollToKey("post:1")
        compose.onNodeWithTag("about-place:costs", useUnmergedTree = true).assertTextEquals("About “What it costs”")
        compose.onAllNodes(hasText("Too high?") and hasAnyAncestor(hasTestTag("post:1")), useUnmergedTree = true).assertCountEquals(1)
        compose.onNodeWithText("[place #costs: What it costs]", substring = true).assertDoesNotExist()
        compose.onNodeWithTag("item-scroll").performScrollToKey("places")
        compose.onNodeWithTag("place-comments:costs", useUnmergedTree = true).assertExists()
        compose.onNodeWithTag("place-comments:gone", useUnmergedTree = true).assertExists()
        compose.onAllNodesWithTag("place-not-in-page", useUnmergedTree = true).assertCountEquals(1)
        val inPlaces = hasAnyAncestor(hasTestTag("place-comments"))
        compose.onAllNodes(hasText("Plain words") and inPlaces, useUnmergedTree = true).assertCountEquals(0)
        compose.onAllNodes(hasText("Too high?") and inPlaces, useUnmergedTree = true).assertCountEquals(1)
    }
}
