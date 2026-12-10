package agency.android.inbox.decision

import agency.android.inbox.*
import agency.android.client.inbox.Post
import agency.android.inbox.item.*
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

internal fun decisionSnapshot(item: RequestItem) = fixtureInbox().let { snapshot ->
    snapshot.copy(teams = snapshot.teams.map { team ->
        team.copy(view = team.view.copy(requests = listOf(item.request)), mine = listOf(item.request.id))
    })
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class DecisionInteractionTest {
    private val retryable = DecisionResult.Retryable(java.time.Instant.now())
    @get:Rule val compose = createComposeRule()
    private val item = fixtureItem()
    private val draft = ItemDraft(item.key, "go", "My comment")
    private val scope = DecisionScope("https://node.example", item.accountId)

    @Test fun confirmationMovesImmediatelyToRecentWhereAnUnreachedDecisionWaitsAndARefusedOneIsDiscardedToItsDraft() {
        lateinit var session: DecisionSession
        var calls = emptyList<DecisionAttempt>()
        var result = CompletableDeferred<DecisionResult>()
        compose.setContent { InboxTheme {
            session = rememberDecisionSession(scope, onConfirmationChange = {}, onSubmit = { calls = calls + it; result.await() })
            DecisionInboxScreen(session, DecisionInboxRead(scope, inboxReading(decisionSnapshot(item))), true, {}, {})
        } }
        compose.runOnIdle { session.change(session.state.open(item).edit(item, draft)) }
        compose.onNodeWithTag("decide").performScrollTo().performClick()
        compose.onNodeWithTag("decision-confirmation").assertIsDisplayed()
        compose.onNodeWithTag("decision-confirmation").assert(!hasAnyDescendant(hasText("First explanation")))
        compose.runOnIdle { assertTrue(calls.isEmpty()) }
        compose.onNodeWithTag("confirm-send").performScrollTo().performClick()
        compose.onNodeWithTag("decision-confirmation").assertDoesNotExist()
        compose.onNodeWithTag("item-scroll").assertDoesNotExist()
        compose.onNodeWithTag("recent-decisions").assertExists()
        compose.onNodeWithText("Could not be sent").assertDoesNotExist()
        compose.runOnIdle { assertEquals(1, calls.size); result.complete(retryable.copy(retryAfterSeconds = 3_600)) }
        // Not reached: it is tried again by itself and says when (the node asked for an hour); it can be sent now, and is not discarded.
        val words = InboxWords.forLanguage("en")
        compose.onNodeWithText(words.text("decided.retryingAt", "when" to retryWhen(java.time.Duration.ofHours(1), java.util.Locale.ENGLISH))).assertExists()
        compose.onNodeWithText("Could not be sent").assertDoesNotExist()
        compose.onNodeWithContentDescription("Discard: Release the update?").assertDoesNotExist()
        compose.runOnIdle { result = CompletableDeferred() }
        compose.onNodeWithContentDescription("Send again: Release the update?").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(2, calls.size); assertEquals(calls[0].command, calls[1].command)
            result.complete(decisionHttpFailure(409, "not allowed", java.time.Instant.now())) }
        compose.onNodeWithText("Could not be sent").assertExists()
        compose.onNodeWithContentDescription("Discard: Release the update?").performScrollTo().performClick()
        compose.onNodeWithTag("recent-decisions").assertDoesNotExist()
        compose.runOnIdle { session.change(session.state.open(item)); assertEquals(draft, session.state.draft(item)) }
        compose.onNodeWithTag("option:go").assertIsOn()
        compose.onNodeWithTag("answer-text").assertTextContains("My comment")
    }

    @Test fun explanationChangeClosesConfirmationAndAcknowledgementForcesTheNextOne() {
        lateinit var session: DecisionSession
        var current by mutableStateOf(item)
        compose.setContent { InboxTheme {
            session = rememberDecisionSession(scope, onConfirmationChange = {}, onSubmit = { fail("Held decision submitted"); DecisionResult.Unexpected() })
            DecisionInboxScreen(session, DecisionInboxRead(scope, inboxReading(decisionSnapshot(current))), true, {}, {})
        } }
        compose.runOnIdle { session.change(session.state.open(item).edit(item, draft)) }
        compose.onNodeWithTag("decide").performScrollTo().performClick()
        compose.onNodeWithTag("decision-confirmation").assertExists()
        compose.runOnIdle {
            session.change(session.state.copy(confirmBefore = false))
            current = item.copy(request = item.request.copy(context = "New explanation"))
        }
        compose.onNodeWithTag("decision-confirmation").assertDoesNotExist()
        compose.onNodeWithTag("item-scroll").performScrollToIndex(0)
        compose.onNodeWithTag("explanation-read").assertIsDisplayed()
        val title = compose.onNodeWithText("Release the update?").getUnclippedBoundsInRoot()
        val notice = compose.onNodeWithTag("explanation-changed").getUnclippedBoundsInRoot()
        val box = compose.onNodeWithTag("decide-box").getUnclippedBoundsInRoot()
        assertTrue(title.bottom <= notice.top)
        assertTrue(notice.bottom <= box.top)
        compose.onNodeWithTag("decide").performScrollTo().assertIsNotEnabled()
        compose.onNodeWithTag("comment").performScrollTo().assertIsNotEnabled()
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasText("New explanation"))
        compose.onNodeWithText("New explanation").assertIsDisplayed()
        compose.onNodeWithTag("item-scroll").performScrollToNode(hasTestTag("explanation-read"))
        compose.onNodeWithTag("explanation-read").performClick()
        compose.onNodeWithTag("item-scroll").performScrollToIndex(0)
        compose.onNodeWithTag("comment").performScrollTo().performClick()
        compose.onNodeWithText("Only a comment is sent.").assertExists()
        compose.onNodeWithText("Note: My comment").assertExists()
        compose.onNodeWithTag("decision-confirmation").assert(!hasAnyDescendant(hasText("New explanation")))
    }

    @Test fun scopeSwitchDiscardsUiStateAndIgnoresTheOldSubmissionResult() {
        lateinit var session: DecisionSession
        var currentScope by mutableStateOf(scope)
        val result = CompletableDeferred<DecisionResult>()
        compose.setContent { InboxTheme {
            session = rememberDecisionSession(currentScope, false, {}, { result.await() })
            DecisionInboxScreen(session, DecisionInboxRead(scope, inboxReading(decisionSnapshot(item))), true, {}, {})
        } }
        compose.runOnIdle {
            session.change(session.state.open(item).edit(item, draft))
            session.apply(session.state.request(item, item.response(draft)!!, true))
        }
        compose.onNodeWithTag("recent-decisions").assertExists()
        compose.runOnIdle { currentScope = scope.copy(node = "https://other.example") }
        compose.onNodeWithTag("recent-decisions").assertDoesNotExist()
        compose.onNodeWithText("Release the update?").assertDoesNotExist()
        compose.runOnIdle { result.complete(retryable) }
        compose.runOnIdle { assertTrue(session.state.recent.isEmpty()); assertTrue(session.state.drafts.isEmpty()) }
    }

    @Test fun settingsRestoreConfirmationAndOptOutReachesTheHost() {
        lateinit var session: DecisionSession
        var preferences = emptyList<Boolean>()
        compose.setContent { InboxTheme {
            session = rememberDecisionSession(scope, false, { preferences = preferences + it }, { DecisionResult.Accepted })
            DecisionConfirmationSetting(session.state.confirmBefore, { session.change(session.state.copy(confirmBefore = it)) }, InboxWords.forLanguage("en"))
        } }
        compose.onNodeWithTag("confirm-setting").assertIsOff().performClick().assertIsOn()
        compose.runOnIdle {
            assertEquals(listOf(true), preferences)
            session.change(session.state.open(item).edit(item, draft))
            session.apply(session.state.request(item, item.response(draft)!!, true))
            assertNotNull(session.state.confirmation)
            session.apply(session.state.confirm(item, true, true))
            assertEquals(listOf(true, false), preferences)
        }
    }

    @Test fun acceptedRequestReturnsToTheListAndCanBeOpenedAfterTheAuthorReplies() {
        lateinit var session: DecisionSession
        var current by mutableStateOf(item)
        val card = hasText("Release the update?") and hasClickAction()
        compose.setContent { InboxTheme {
            session = rememberDecisionSession(scope, false, {}, { DecisionResult.Accepted })
            DecisionInboxScreen(session, DecisionInboxRead(scope, inboxReading(decisionSnapshot(current))), true, {}, {})
        } }
        compose.runOnIdle {
            session.change(session.state.open(item).edit(item, draft))
            session.apply(session.state.request(item, item.response(draft)!!, true))
        }
        compose.runOnIdle { assertEquals(DecisionPhase.ACCEPTED, session.state.recent.single().phase) }
        compose.onNode(card).assertDoesNotExist()
        compose.runOnIdle {
            current = item.copy(request = item.request.copy(thread = listOf(
                Post("owner", "My comment", "2026-12-01T10:00:00Z", by = item.accountId, choice = "go"),
                Post("lead", "One more question.", "2026-12-02T09:00:00Z"))))
        }
        compose.onNodeWithTag("inbox-list-scroll").performScrollToNode(card)
        compose.onNode(card).performClick()
        compose.onNodeWithTag("item-scroll").assertExists()
        compose.onNodeWithTag("option:wait").performScrollTo().performClick().assertIsOn()
        compose.onNodeWithTag("decide").performScrollTo().assertIsEnabled()
    }
}
