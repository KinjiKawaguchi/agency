package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.RequestPage
import agency.android.inbox.InboxTheme
import agency.android.inbox.InboxWords
import agency.android.inbox.item.explanation.page.PageContent
import agency.android.inbox.item.explanation.page.PageLauncher
import agency.android.inbox.item.explanation.page.PageUnavailable
import agency.android.inbox.item.explanation.page.PageNews
import agency.android.inbox.item.explanation.page.PageWord
import android.view.SurfaceView
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.*
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.unit.dp
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A request's page in its frame: what the screen says in each step of the page's life, with a host that is played by the test and a clock the test moves. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PageFrameTest {
    @get:Rule val compose = createComposeRule()
    private val page = RequestPage("<p>The chart</p>", "A chart of the week: up by two.")
    private val words = InboxWords.forLanguage("en")
    private var now = 1_000L

    /** The host, played: it keeps what the screen gave it and says what the test says. */
    private class FakeHost : PageLauncher {
        class Start(val content: PageContent, val onWord: (PageWord) -> Unit, val onNews: (PageNews) -> Unit, val onEnded: (PageUnavailable?) -> Unit) { var closed = 0 }
        val starts = mutableListOf<Start>()
        override fun launch(target: SurfaceView, content: PageContent, onWord: (PageWord) -> Unit, onNews: (PageNews) -> Unit, onEnded: (PageUnavailable?) -> Unit): AutoCloseable {
            val start = Start(content, onWord, onNews, onEnded).also { starts += it }
            return AutoCloseable { start.closed += 1 }
        }
    }

    private fun show(host: FakeHost, wide: Boolean = false) {
        compose.mainClock.autoAdvance = false
        compose.setContent { InboxTheme { PageFrame(page, "Writer", words, wide, null, host, { now }) } }
        advance(0)
    }

    /** Time passes by the test's clock and the screen's: in steps of half a second, as the screen reads the clock. */
    private fun advance(ms: Long) {
        repeat((ms / 500).toInt()) { now += 500; compose.mainClock.advanceTimeBy(500) }
        repeat(3) { compose.mainClock.advanceTimeByFrame() }
        compose.waitForIdle()
    }

    /** A change made outside the screen's own code: the screen is told about it as it is by the host's own callbacks. */
    private fun change(action: () -> Unit) {
        compose.runOnIdle { action(); Snapshot.sendApplyNotifications() }
        advance(0)
    }

    private fun hostSays(host: FakeHost, word: PageWord) = change { host.starts.last().onWord(word) }

    @Test fun theFrameHasItsFullHeightAndSaysItIsDrawingInsideItUntilThePageIsDrawn() {
        val host = FakeHost()
        show(host)
        compose.onNodeWithText("Writer’s page").assertIsDisplayed()
        val density = compose.density.density
        assertEquals(340f, compose.onNodeWithTag("explanation-page").fetchSemanticsNode().size.height / density, 0.5f)
        compose.onNodeWithTag("page-drawing").assertIsDisplayed()
        assertEquals(1, host.starts.size)
        assertEquals(page.html, host.starts[0].content.html)
        assertEquals(page.fallback, host.starts[0].content.fallback)
        hostSays(host, PageWord.DRAWN)
        advance(0)
        compose.onNodeWithTag("page-drawing").assertDoesNotExist()
        compose.onNodeWithTag("explanation-page").assertIsDisplayed()
        assertEquals(340f, compose.onNodeWithTag("explanation-page").fetchSemanticsNode().size.height / density, 0.5f)
    }

    @Test fun whatTheHostSaysOfTheDrawnPageGoesToTheScreenAsItCame() {
        val host = FakeHost()
        val told = mutableListOf<PageNews>()
        compose.mainClock.autoAdvance = false
        compose.setContent { InboxTheme { PageFrame(page, "Writer", words, false, null, host, { now }, onNews = { told += it }) } }
        advance(0)
        hostSays(host, PageWord.DRAWN)
        val news = PageNews(agency.android.inbox.item.explanation.page.PageNewsWord.PLACES, "[]")
        change { host.starts.last().onNews(news) }
        assertEquals(listOf(news), told)
    }

    @Test fun aWideScreenGivesTheFrameMoreHeight() {
        show(FakeHost(), wide = true)
        assertEquals(420f, compose.onNodeWithTag("explanation-page").fetchSemanticsNode().size.height / compose.density.density, 0.5f)
    }

    @Test fun aPageNotDrawnInTimeIsEndedAsSlowAndItsWordsStandInItsPlaceWithTheWayToLoadItAgainCountedDown() {
        val host = FakeHost()
        show(host)
        advance(10_000)
        compose.onNodeWithTag("explanation-page").assertDoesNotExist()
        compose.onNodeWithTag("page-note").assertTextEquals("The page did not finish drawing in time and was closed. What it says:")
        compose.onNodeWithTag("page-fallback").assertTextEquals(page.fallback)
        compose.onNodeWithTag("page-load-again").assertIsNotEnabled().assertTextContains("You can load it again in 50 s")
        assertEquals("the host's end of the page was let go", 1, host.starts[0].closed)
        advance(50_000)
        compose.onNodeWithTag("page-load-again").assertIsEnabled().assertTextEquals("Load it again")
    }

    @Test fun aFrameThatNeverGetsASizeIsEndedAsSlowAndNeverGivenToTheHost() {
        val host = FakeHost()
        compose.mainClock.autoAdvance = false
        compose.setContent { InboxTheme { Box(Modifier.width(0.dp)) { PageFrame(page, "Writer", words, false, null, host, { now }) } } }
        advance(0)
        advance(9_500)
        assertEquals(0, host.starts.size)
        compose.onNodeWithTag("page-drawing").assertExists()
        advance(500)
        compose.onNodeWithTag("explanation-page").assertDoesNotExist()
        compose.onNodeWithTag("page-note").assertTextEquals("The page did not finish drawing in time and was closed. What it says:")
        compose.onNodeWithTag("page-fallback").assertTextEquals(page.fallback)
        assertEquals(0, host.starts.size)
    }

    @Test fun loadingItAgainStartsTheFrameAndTheHostAgainAndTheCountStartsAgainWithIt() {
        val host = FakeHost()
        show(host)
        advance(10_000)
        advance(50_000)
        compose.onNodeWithTag("page-load-again").performClick()
        change {}
        advance(1_000)
        assertEquals(2, host.starts.size)
        compose.onNodeWithTag("page-drawing").assertIsDisplayed()
        advance(10_000)
        // The count is from the start of the attempt: eleven seconds have passed since it, a second of them before the page was ended.
        compose.onNodeWithTag("page-load-again").assertTextContains("You can load it again in 49 s")
    }

    @Test fun aPageThatTriesToMoveItsFrameIsEndedAtOnce() {
        val host = FakeHost()
        show(host)
        hostSays(host, PageWord.DRAWN)
        hostSays(host, PageWord.MOVED)
        advance(0)
        compose.onNodeWithTag("page-note").assertTextEquals("The page tried to move its frame and was closed. What it says:")
        compose.onNodeWithTag("explanation-page").assertDoesNotExist()
    }

    @Test fun aDrawnPageThatStopsAnsweringIsEndedAndOneThatAnswersIsNot() {
        val host = FakeHost()
        show(host)
        hostSays(host, PageWord.DRAWN)
        repeat(4) { advance(2_000); hostSays(host, PageWord.BEAT) }
        compose.onNodeWithTag("explanation-page").assertIsDisplayed()
        advance(6_000)
        compose.onNodeWithTag("page-note").assertTextEquals("The page stopped answering and was closed. What it says:")
    }

    @Test fun aPageTheHostCannotDrawIsRefusedWithItsWordsAndNoWayToLoadItAgain() {
        val host = FakeHost()
        show(host)
        change { host.starts[0].onEnded(PageUnavailable.NO_PROXY_OVERRIDE) }
        compose.onNodeWithTag("page-note").assertTextEquals("The page could not be drawn here. What it says:")
        compose.onNodeWithTag("page-fallback").assertTextEquals(page.fallback)
        compose.onNodeWithTag("page-load-again").assertDoesNotExist()
    }

    @Test fun theHostIsLetGoWhenTheFrameLeavesTheScreen() {
        val host = FakeHost()
        var isShown by mutableStateOf(true)
        compose.mainClock.autoAdvance = false
        compose.setContent { InboxTheme { if (isShown) PageFrame(page, "Writer", words, false, null, host, { now }) } }
        advance(0)
        assertEquals(0, host.starts[0].closed)
        change { isShown = false }
        assertEquals(1, host.starts[0].closed)
    }

    @Test fun aChangeOfTheFramesSizeDoesNotStartThePageAgain() {
        val host = FakeHost()
        var wide by mutableStateOf(false)
        compose.mainClock.autoAdvance = false
        compose.setContent { InboxTheme { PageFrame(page, "Writer", words, wide, null, host, { now }) } }
        advance(0)
        change { wide = true }
        advance(1_000)
        assertEquals(420f, compose.onNodeWithTag("explanation-page").fetchSemanticsNode().size.height / compose.density.density, 0.5f)
        assertEquals(1, host.starts.size)
    }

    @Test fun aReplacedPageIsDrawnByANewFrameAndTheHostOfTheOldOneIsLetGo() {
        val host = FakeHost()
        var shown by mutableStateOf(page)
        compose.mainClock.autoAdvance = false
        compose.setContent { InboxTheme { PageFrame(shown, "Writer", words, false, null, host, { now }) } }
        advance(0)
        change { shown = RequestPage("<p>Another</p>", "Another chart.") }
        advance(1_000)
        assertEquals(2, host.starts.size)
        assertEquals("<p>Another</p>", host.starts[1].content.html)
        assertEquals(1, host.starts[0].closed)
        assertEquals(0, host.starts[1].closed)
    }

    @Test fun inAPreviewNoHostIsStartedAndTheWordsStandInThePagesPlace() {
        val host = FakeHost()
        compose.setContent { InboxTheme { androidx.compose.runtime.CompositionLocalProvider(LocalInspectionMode provides true) {
            PageFrame(page, "Writer", words, false, null, host, { now })
        } } }
        compose.onNodeWithTag("page-fallback").assertTextEquals(page.fallback)
        assertEquals(0, host.starts.size)
    }
}
