package agency.android.inbox

import agency.android.client.reading.Reading
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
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
class PullToReadAgainTest {
    @get:Rule val compose = createComposeRule()
    private var reads = 0

    private fun show(rereading: InboxRereading = InboxRereading()) {
        compose.setContent {
            InboxTheme { InboxScreen(Reading.Unreadable(emptyList()), InboxListState(), {}, { reads++ }, {}, rereading = rereading) }
        }
    }

    @Test fun `pulling the list down reads it again`() {
        show()
        compose.onNodeWithTag("pull-to-read-again").performTouchInput { swipeDown() }
        compose.waitForIdle()
        assertEquals(1, reads)
    }

    @Test fun `a failed read says why, with a button that reads again`() {
        show(InboxRereading(failure = "The node could not be reached."))
        compose.onNodeWithText("The node could not be reached.").assertExists()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, reads)
    }

    @Test fun `a screen reader can read again without pulling`() {
        show()
        val actions = compose.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.CustomActions))
            .fetchSemanticsNodes().flatMap { it.config[SemanticsActions.CustomActions] }
        val again = actions.first { it.label == "Read again" }
        compose.runOnIdle { assertTrue(again.action()) }
        assertEquals(1, reads)
    }

    @Test fun `a read that was asked for is said to a screen reader`() {
        show(InboxRereading(isAsked = true))
        compose.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.LiveRegion) and
            hasContentDescription(InboxWords.forLanguage("en").text("loading"))).assertExists()
    }
}
