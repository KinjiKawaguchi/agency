package agency.android.inbox.decision

import agency.android.inbox.*
import agency.android.inbox.item.*
import androidx.compose.ui.test.*
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Clock
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class DecisionResultInteractionTest {
    @get:Rule val compose = createComposeRule()
    private val item = fixtureItem()
    private val draft = ItemDraft(item.key, "go", "My words")
    private val scope = DecisionScope("https://node.example", item.accountId)
    private lateinit var session: DecisionSession
    private val signedAt = Instant.parse("2026-12-01T12:00:00Z")
    private var now = signedAt
    private var signInRequests = 0
    private val clock = object : Clock() {
        override fun instant() = now
        override fun getZone(): ZoneId = ZoneOffset.UTC
        override fun withZone(zone: ZoneId): Clock = this
    }

    private fun show(onDiscard: suspend (DecisionCommand) -> Unit = {}, submit: suspend (DecisionAttempt) -> DecisionResult) {
        compose.setContent { InboxTheme {
            session = rememberDecisionSession(scope, false, {}, submit, clock, { signInRequests++ }, onDiscard)
            DecisionInboxScreen(session, DecisionInboxRead(scope, inboxReading(decisionSnapshot(item))), true, {}, {})
        } }
        compose.runOnIdle {
            session.change(session.state.open(item).edit(item, draft))
            session.apply(session.state.request(item, item.response(draft)!!, true))
        }
    }

    @Test fun refusalShowsTheReaderReasonWithoutRetryAndDiscardRestoresTheDraft() {
        show { DecisionResult.Refused(DecisionReason.fromNode("This request is closed.", 409)) }
        compose.onNodeWithText("The node refused the decision.").assertExists()
        compose.onNodeWithText("This request is closed.").assertExists()
        compose.onNodeWithText("It does not reach the home node. Discarding it puts the request back in the list, with what you wrote.").assertDoesNotExist()
        compose.onNodeWithContentDescription("Send again: Release the update?").assertDoesNotExist()
        compose.onNodeWithContentDescription("Discard: Release the update?").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(draft, session.state.draft(item)); assertTrue(session.state.recent.isEmpty()) }
    }

    @Test fun unreachableRetriesTheSameCommandButExpiresBeforeCallingTheHostAgain() {
        var calls = emptyList<DecisionAttempt>()
        show { calls = calls + it; DecisionResult.Retryable(signedAt, retryAfterSeconds = 3_600) }
        compose.onNodeWithContentDescription("Send again: Release the update?").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(2, calls.size); assertEquals(calls[0].command, calls[1].command) }
        compose.runOnIdle { now = signedAt.plusSeconds(DECISION_MAX_AGE_SECONDS + 1) }
        compose.onNodeWithContentDescription("Send again: Release the update?").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(2, calls.size) }
        compose.onNodeWithText("This decision was signed more than seven days ago. Discard it and decide again.").assertExists()
        compose.onNodeWithContentDescription("Send again: Release the update?").assertDoesNotExist()
    }

    @Test fun admission401ResumesAfterSignInWithTheSameCommand() = signInResumes(401, SIGN_IN_AGAIN)

    @Test fun accessRedirectResumesAfterSignInWithTheSameCommand() = signInResumes(302, null)

    private fun signInResumes(status: Int, reason: String?) {
        var calls = emptyList<DecisionAttempt>()
        show { attempt ->
            calls = calls + attempt
            if (calls.size == 1) decisionHttpFailure(status, reason, signedAt) else DecisionResult.Accepted
        }
        compose.onNodeWithText("Your sign-in expired. Sign in again and this decision is sent.").assertExists()
        compose.onNodeWithText("Discarding it puts the request back in the list, with what you wrote.").assertExists()
        compose.onNodeWithContentDescription("Send again: Release the update?").assertDoesNotExist()
        compose.runOnIdle {
            assertEquals(1, signInRequests)
            session.retry(calls.single().command.id, true)
            session.resumeAfterSignIn(scope, false)
            session.resumeAfterSignIn(scope.copy(account = "another"), true)
            session.resumeAfterSignIn(scope.copy(node = "https://other.example"), true)
        }
        compose.runOnIdle { assertEquals(1, calls.size); session.resumeAfterSignIn(scope, true) }
        compose.runOnIdle {
            assertEquals(2, calls.size)
            assertEquals(calls[0].command, calls[1].command)
            assertEquals(signedAt, session.state.recent.single().signedAt)
            assertEquals(DecisionResult.Accepted, session.state.recent.single().result)
            session.resumeAfterSignIn(scope, true)
        }
        compose.runOnIdle { assertEquals(2, calls.size) }
    }

    @Test fun discardDropsTheRetainedCommandOnceAndCannotResumeOrRetry() {
        var calls = emptyList<DecisionAttempt>()
        var discarded = emptyList<DecisionCommand>()
        var retained = emptySet<String>()
        show(onDiscard = { command ->
            assertTrue(session.state.recent.any { it.command == command })
            discarded = discarded + command
            retained = retained - command.id
        }) {
            calls = calls + it
            retained = retained + it.command.id
            DecisionResult.Retryable(signedAt, kind = RetryKind.SIGN_IN)
        }
        compose.onNodeWithContentDescription("Discard: Release the update?").performScrollTo().performClick()
        compose.runOnIdle {
            assertEquals(listOf(calls.single().command), discarded)
            assertTrue(retained.isEmpty())
            assertTrue(session.state.recent.isEmpty())
            assertEquals(draft, session.state.draft(item))
            val id = calls.single().command.id
            session.discard(id)
            session.discard("unknown")
            session.resumeAfterSignIn(scope, true)
            session.retry(id, true)
            session.change(session.state.complete(calls.single(), DecisionResult.Accepted, signedAt))
        }
        compose.runOnIdle { assertEquals(1, calls.size); assertEquals(1, discarded.size); assertTrue(session.state.recent.isEmpty()) }
    }

    @Test fun failedHostDiscardKeepsTheRowAndDraftUntilCleanupSucceeds() {
        var cleanupWorks = false
        var callbacks = 0
        show(onDiscard = { callbacks++; if (!cleanupWorks) error("private storage detail") }) { decisionHttpFailure(409, "not allowed", signedAt) }
        compose.onNodeWithContentDescription("Discard: Release the update?").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(1, callbacks); assertEquals(1, session.state.recent.size); cleanupWorks = true }
        compose.onNodeWithText("private storage detail", substring = true).assertDoesNotExist()
        compose.onNodeWithContentDescription("Discard: Release the update?").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(2, callbacks); assertTrue(session.state.recent.isEmpty()); assertEquals(draft, session.state.draft(item)) }
    }

    @Test fun asynchronousDiscardHoldsTheRowAndBlocksRetryUntilDurableRemovalCompletes() {
        val released = kotlinx.coroutines.CompletableDeferred<Unit>()
        var callbacks = 0
        var sends = 0
        show(onDiscard = { callbacks++; released.await() }) { sends++; DecisionResult.Retryable(signedAt) }
        val id = compose.runOnIdle { session.state.recent.single().command.id }
        compose.runOnIdle { session.discard(id) }
        compose.runOnIdle {
            assertEquals(1, session.state.recent.size)
            session.retry(id, true)
            session.discard(id)
        }
        compose.runOnIdle { assertEquals(1, sends); assertEquals(1, callbacks); released.complete(Unit) }
        compose.runOnIdle { assertTrue(session.state.recent.isEmpty()); assertEquals(draft, session.state.draft(item)) }
    }

    @Test fun aHostThatDidNotRetainOrSendTheDecisionRestoresTheDraft() {
        show { throw DecisionNotSent() }
        compose.runOnIdle {
            assertTrue(session.state.recent.isEmpty())
            assertEquals(item.key, session.state.selected)
            assertEquals(draft, session.state.draft(item))
        }
        compose.onNodeWithText("The result of sending could not be confirmed.", substring = true).assertDoesNotExist()
        compose.onNodeWithTag("answer-text").assertTextContains("My words")
    }

    @Test fun aHostRetainedSessionRefreshesExpiryWhenItsScreenReturns() {
        val step = DecisionFlow(scope, confirmBefore = false).open(item).edit(item, draft)
            .request(item, checkNotNull(item.response(draft)), true)
        val queued = step.state.complete(checkNotNull(step.attempt), DecisionResult.Retryable(signedAt), signedAt)
        now = signedAt.plusSeconds(DECISION_MAX_AGE_SECONDS + 1)
        compose.setContent {
            val jobs = rememberCoroutineScope()
            session = remember { DecisionSession(queued, jobs, { error("Expired decision submitted") }, {}, clock) }
            InboxTheme { DecisionInboxScreen(session, DecisionInboxRead(scope, inboxReading(decisionSnapshot(item))), true, {}, {}) }
        }
        compose.onNodeWithText("This decision was signed more than seven days ago. Discard it and decide again.").assertExists()
        compose.onNodeWithContentDescription("Send again: Release the update?").assertDoesNotExist()
        compose.runOnIdle { assertEquals(DecisionResult.Expired, session.state.recent.single().result) }
    }

    @Test fun unexpectedExceptionDoesNotLeakItsMessageOrOfferRetry() {
        show { throw IllegalStateException("internal diagnostic") }
        compose.onNodeWithText("The result of sending could not be confirmed. It may have reached the team. If it did, deciding again is refused.").assertExists()
        compose.onNodeWithText("internal diagnostic", substring = true).assertDoesNotExist()
        compose.onNodeWithContentDescription("Send again: Release the update?").assertDoesNotExist()
    }
}
