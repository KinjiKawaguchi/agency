package agency.android.inbox

import agency.android.client.reading.Reading
import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class InboxInteractionTest {
    @get:Rule val compose = createComposeRule()

    @Test fun foldSearchAndRemoveConditions() {
        compose.setContent {
            var ui by remember { mutableStateOf(InboxListState()) }
            InboxTheme { InboxScreen(inboxReading(fixtureInbox()), ui, { ui = it }, {}, {}) }
        }
        compose.onNodeWithText("Make a key?").assertExists()
        compose.onNodeWithTag("group:QUESTIONS").performClick()
        compose.onNodeWithText("Make a key?").assertDoesNotExist()
        compose.onNode(hasSetTextAction()).performTextInput("key")
        compose.onNodeWithText("Make a key?").assertExists()
        compose.onNode(hasSetTextAction()).performTextReplacement("unmatched words")
        compose.onNodeWithText("No request matches").assertExists()
        compose.onNodeWithText("Remove all conditions").performScrollTo().performClick()
        compose.onNodeWithText("No request matches").assertDoesNotExist()
        compose.onNodeWithTag("group:QUESTIONS").performClick()
        compose.onNodeWithText("Make a key?").assertExists()
    }

    @Test fun placeAndAuthorFiltersHaveRemovableConditions() {
        val snapshot = fixtureInbox()
        val author = snapshot.entries().first { it.request != null }.author!!
        val words = InboxWords.forLanguage("en")
        val org = words.text("filters.orgAll", "org" to "Acme")
        var ui by mutableStateOf(InboxListState())
        compose.setContent { InboxTheme { InboxScreen(inboxReading(snapshot), ui, { ui = it }, {}, {}) } }
        compose.onNodeWithTag("kind:SIGNATURES").performClick()
        compose.onNodeWithText("Make a key?").assertDoesNotExist()
        compose.onNodeWithTag("kind:ALL").performClick()
        compose.onNodeWithText("Make a key?").assertExists()
        compose.onNodeWithText("Filter").performClick()
        compose.onNode(hasText(org) and hasAnyAncestor(isDialog())).performClick()
        compose.onNode(hasText(author) and hasAnyAncestor(isDialog())).performClick()
        compose.onNodeWithText(words.text("bar.close")).performClick()
        compose.runOnIdle {
            assertEquals(setOf("acme"), ui.conditions.places)
            assertEquals(setOf(author), ui.conditions.authors)
        }
        compose.onNodeWithContentDescription(words.text("applied.drop", "what" to author)).performClick()
        compose.runOnIdle { assertEquals(emptySet<String>(), ui.conditions.authors) }
        compose.onNodeWithContentDescription(words.text("applied.drop", "what" to org)).performClick()
        compose.runOnIdle { assertEquals(InboxConditions(), ui.conditions) }
    }

    @Test fun loadingHasNoInventedCountAndReadAgainWorks() {
        var state by mutableStateOf<InboxReading>(Reading.Loading)
        compose.setContent {
            var ui by remember { mutableStateOf(InboxListState()) }
            InboxTheme { InboxScreen(state, ui, { ui = it }, { state = inboxReading(fixtureInbox()) }, {}) }
        }
        compose.onNodeWithContentDescription("Reading the requests.").assertExists()
        compose.onNodeWithText("Requests for you: 0", substring = true).assertDoesNotExist()
        compose.runOnIdle { state = inboxFailure(NodeFailure(Failure.TRANSPORT)) }
        compose.onNodeWithText("Requests could not be read").assertExists()
        compose.onNodeWithText("Read again").performClick()
        compose.onNodeWithText("Make a key?").assertExists()
    }

    @Test fun unreadableTeamHidesSummaryAndEmptyState() {
        val base = fixtureInbox()
        val team = base.teams.single().copy(
            view = base.teams.single().view.copy(requests = emptyList()), mine = emptyList(),
            source = base.teams.single().source.copy(error = "unreachable"),
        )
        val partial = base.copy(me = base.me.copy(rootChanges = emptyList()), teams = listOf(team))
        var ui by mutableStateOf(InboxListState())
        compose.setContent {
            InboxTheme { InboxScreen(inboxReading(partial), ui, { ui = it }, {}, {}) }
        }
        compose.onNodeWithText("Requests for you", substring = true).assertDoesNotExist()
        compose.onNodeWithText("No requests", substring = true).assertDoesNotExist()
        compose.onNodeWithText("Read again").performScrollTo().assertExists()
    }

    @Test fun unreadableTeamShowsMatchingCountWithoutTotal() {
        val base = fixtureInbox()
        val team = base.teams.single().copy(source = base.teams.single().source.copy(error = "unreachable"))
        val partial = base.copy(teams = listOf(team))
        var ui by mutableStateOf(InboxListState())
        compose.setContent {
            InboxTheme { InboxScreen(inboxReading(partial), ui, { ui = it }, {}, {}) }
        }
        compose.onNode(hasSetTextAction()).performTextInput("key")
        compose.onNodeWithText("1 request matches.").assertExists()
        compose.onNodeWithText("of", substring = true).assertDoesNotExist()
    }
}
