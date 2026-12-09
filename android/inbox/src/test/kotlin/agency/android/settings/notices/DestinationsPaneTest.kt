package agency.android.settings.notices

import agency.android.client.notices.Destination
import agency.android.client.notices.DestinationKind
import agency.android.client.notices.DestinationList
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class DestinationsPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private val now = Instant.parse("2026-12-09T12:00:00Z")
    private fun place(kind: DestinationKind, id: String, label: String, at: String) = Destination(kind, id, label, Instant.parse(at))
    private fun show(list: DestinationList) = compose.setContent { InboxTheme { DestinationsPane(list, words, now = { now }) } }

    @Test fun eachPlaceIsDrawnByItsNameItsKindAndWhenItRegisteredAndNeverByItsId() {
        show(DestinationList(listOf(
            place(DestinationKind.BROWSER, "b1", "Chrome (MacBook)", "2026-12-09T10:00:00Z"),
            place(DestinationKind.APP, "a1", "Pixel", "2026-12-06T12:00:00Z"))))
        compose.onNodeWithText("Chrome (MacBook)").assertExists()
        compose.onNodeWithText("Pixel").assertExists()
        compose.onNodeWithText("Browser").assertExists()
        compose.onNodeWithText("iPhone or Mac app").assertExists()
        compose.onNodeWithText("registered 2 hours ago").assertExists()
        compose.onNodeWithText("registered 3 days ago").assertExists()
        compose.onNodeWithText("b1", substring = true).assertDoesNotExist()
        compose.onNodeWithText("a1", substring = true).assertDoesNotExist()
        compose.onNodeWithTag("destinations-none").assertDoesNotExist()
    }

    @Test fun placesAreDrawnInTheOrderTheyAreGiven() {
        show(DestinationList(listOf(
            place(DestinationKind.BROWSER, "b1", "First", "2026-12-09T10:00:00Z"), place(DestinationKind.BROWSER, "b2", "Second", "2026-12-09T10:00:00Z"),
            place(DestinationKind.APP, "a1", "Third", "2026-12-09T10:00:00Z"))))
        val tops = listOf("First", "Second", "Third").map { compose.onNodeWithText(it).fetchSemanticsNode().boundsInRoot.top }
        assertEquals(tops.sorted(), tops)
    }

    @Test fun aNodeThatSendsNowhereSaysSoAndOnlyThen() {
        show(DestinationList(emptyList()))
        compose.onNodeWithTag("destinations-none").assertExists()
        compose.onNodeWithText("This node sends notices nowhere.").assertExists()
    }

    @Test fun theCountIsOfEveryPlace() {
        val one = place(DestinationKind.BROWSER, "b1", "A", "2026-12-09T10:00:00Z")
        assertEquals(0, destinationCount(DestinationList(emptyList())))
        assertEquals(3, destinationCount(DestinationList(listOf(one, one.copy(id = "b2"), one.copy(kind = DestinationKind.APP, id = "a1")))))
    }
}
