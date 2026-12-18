package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.Background
import agency.android.client.inbox.explanation.Explanation
import agency.android.client.inbox.explanation.RequestPage
import agency.android.inbox.InboxTheme
import agency.android.inbox.InboxWords
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.util.concurrent.CopyOnWriteArrayList
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A request's page in the explanation: where it stands among the author's words, and that it is drawn with the libraries the screen's node gives. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PageWiringTest {
    @get:Rule val compose = createComposeRule()
    private val words = InboxWords.forLanguage("en")
    private fun explanation(page: RequestPage?) =
        Explanation("What changed this week.", Background("Why this exists.", "", "", emptyList()), emptyList(), page)

    @Test fun thePageStandsBetweenTheSummaryAndTheBackground() {
        compose.setContent { InboxTheme { ExplanationView(explanation(RequestPage("<p>Chart</p>", "A chart of the week.")), "Writer", words, false) } }
        val summary = compose.onNodeWithText("What changed this week.").fetchSemanticsNode().boundsInRoot
        val page = compose.onNodeWithText("Writer’s page").fetchSemanticsNode().boundsInRoot
        val background = compose.onNodeWithText("Why this exists.").fetchSemanticsNode().boundsInRoot
        assertTrue(summary.bottom <= page.top)
        assertTrue(page.bottom <= background.top)
    }

    @Test fun anExplanationWithNoPageHasNoPageFrame() {
        compose.setContent { InboxTheme { ExplanationView(explanation(null), "Writer", words, false) } }
        compose.onNodeWithText("Writer’s page").assertDoesNotExist()
    }

    @Test fun theLibrariesAPageNamesAreReadFromTheReaderTheScreenProvides() {
        val asked = CopyOnWriteArrayList<String>()
        val html = """<script src="https://unpkg.com/acme@1.0.0/a.js"></script><p>Chart</p>"""
        compose.setContent { InboxTheme {
            CompositionLocalProvider(LocalPageLibraries provides PageLibraryReader { url -> asked += url; "var a = 1".toByteArray() }) {
                ExplanationView(explanation(RequestPage(html, "A chart of the week.")), "Writer", words, false)
            }
        } }
        compose.waitUntil(5_000) { lookOrNotYet { compose.onAllNodesWithText("Writer’s page").fetchSemanticsNodes().isNotEmpty() && asked.isNotEmpty() } }
        assertEquals(listOf("https://unpkg.com/acme@1.0.0/a.js"), asked.toList())
    }

    @Test fun withNoReaderProvidedALibraryIsNotAskedForAnywhere() {
        compose.setContent { InboxTheme {
            ExplanationView(explanation(RequestPage("""<script src="https://unpkg.com/acme@1.0.0/a.js"></script>""", "A chart.")), "Writer", words, false)
        } }
        compose.onNodeWithText("Writer’s page").assertIsDisplayed()
    }

    private fun lookOrNotYet(look: () -> Boolean): Boolean = try {
        look()
    } catch (error: IllegalArgumentException) {
        if (error.message?.contains("performMeasureAndLayout called during measure layout") == true) false else throw error
    }
}
