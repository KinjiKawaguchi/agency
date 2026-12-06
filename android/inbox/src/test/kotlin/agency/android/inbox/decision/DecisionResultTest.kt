package agency.android.inbox.decision

import agency.android.inbox.InboxConditions
import agency.android.inbox.item.*
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test

class DecisionResultTest {
    private val at = Instant.parse("2026-12-01T12:00:00.500Z")
    private val item = fixtureItem()
    private val draft = ItemDraft(item.key, "go", "Keep this draft")
    private val scope = DecisionScope("https://node.example", item.accountId)
    private fun sent() = DecisionFlow(scope, confirmBefore = false).open(item).edit(item, draft)
        .request(item, item.response(draft)!!, true)

    @Test fun permanentRefusalsKeepTheNodeReasonAndNeverRetry() {
        for (status in listOf(400, 401, 403, 404, 409, 410, 422)) {
            val sent = sent()
            val result = decisionHttpFailure(status, "Request is closed", at)
            assertTrue(result is DecisionResult.Refused)
            val state = sent.state.complete(sent.attempt!!, result, at)
            val entry = state.recent.single()
            assertEquals(DecisionPhase.REFUSED, entry.phase)
            assertEquals(status, (entry.result as DecisionResult.Refused).reason.status)
            assertEquals("Request is closed", entry.result.reason.text)
            assertTrue(entry.matches(InboxConditions(query = "unrelated")))
            assertNull(state.retry(entry.command.id, true, at).attempt)
            val discarded = state.discard(entry.command.id)
            assertTrue(discarded.recent.isEmpty())
            assertEquals(draft, discarded.draft(item))
        }
    }

    @Test fun aDecisionThatDidNotReachTheNodeWaitsTheWebsStepsOrWhatTheNodeAskedUpToAnHour() {
        assertEquals(listOf(5L, 15L, 60L, 300L, 300L, 300L), (1..6).map { retryWait(it, null).seconds })
        assertEquals(30L, retryWait(1, 30).seconds)
        assertEquals(60L, retryWait(3, 30).seconds)
        assertEquals(3_600L, retryWait(1, 7_200).seconds)
        assertEquals(5L, retryWait(1, 0).seconds)
        val sent = sent()
        val waiting = sent.state.complete(sent.attempt!!, decisionHttpFailure(503, "busy", at, 120), at).recent.single()
        assertEquals(at.plusSeconds(120), waiting.nextTryAt)
        assertEquals(at.plusSeconds(5), sent.state.complete(sent.attempt!!, DecisionResult.Retryable(at), at).recent.single().nextTryAt)
        assertNull(sent.state.complete(sent.attempt!!, decisionHttpFailure(401, null, at), at).recent.single().nextTryAt)
        assertNull(sent.state.complete(sent.attempt!!, decisionHttpFailure(409, "closed", at, 120), at).recent.single().nextTryAt)
        val again = sent.state.complete(sent.attempt!!, DecisionResult.Retryable(at), at).retry(waiting.command.id, true, at)
        assertNull(again.state.recent.single().nextTryAt)
        assertEquals(at.plusSeconds(15), again.state.complete(again.attempt!!, DecisionResult.Retryable(at), at).recent.single().nextTryAt)
    }

    @Test fun transientStatusesAndUnreachableKeepTheExactCommandForRetry() {
        val results = listOf(DecisionResult.Retryable(at)) + listOf(408, 425, 429, 500, 503, 599)
            .map { decisionHttpFailure(it, "Try later", at) }
        for (result in results) {
            val sent = sent()
            val state = sent.state.complete(sent.attempt!!, result, at)
            assertEquals(DecisionPhase.QUEUED, state.recent.single().phase)
            assertNull(state.retry(sent.attempt.command.id, false, at).attempt)
            val retry = state.retry(sent.attempt.command.id, true, at)
            assertEquals(sent.attempt.command, retry.attempt!!.command)
            assertEquals(2, retry.attempt.number)
            assertEquals(at, retry.state.recent.single().signedAt)
            assertEquals(retry.state, retry.state.complete(sent.attempt, DecisionResult.Accepted, at))
        }
    }

    @Test fun signInResponsesKeepTheSignatureAndWaitForFreshAdmission() {
        for (status in listOf(300, 302, 303, 307, 308, 399, 401)) {
            val result = decisionHttpFailure(status, if (status == 401)
                "sign in again: this sign-in was made with a key the provider does not publish" else null, at)
            assertTrue(result is DecisionResult.Retryable)
            assertEquals(RetryKind.SIGN_IN, (result as DecisionResult.Retryable).kind)
            val sent = sent()
            val queued = sent.state.complete(sent.attempt!!, result, at)
            assertEquals(at, queued.recent.single().signedAt)
            assertNull(queued.retry(sent.attempt.command.id, true, at).attempt)
            val retry = queued.retry(sent.attempt.command.id, true, at, signInCompleted = true)
            assertEquals(sent.attempt.command, retry.attempt!!.command)
            assertEquals(at, retry.state.recent.single().signedAt)
            val expired = queued.retry(sent.attempt.command.id, true,
                at.plusSeconds(DECISION_MAX_AGE_SECONDS + 1), signInCompleted = true)
            assertNull(expired.attempt)
            assertEquals(DecisionResult.Expired, expired.state.recent.single().result)
        }
        for (reason in listOf(null, "invalid device signature", SIGN_IN_AGAIN + " ", SIGN_IN_AGAIN.uppercase())) {
            assertTrue(decisionHttpFailure(401, reason, at) is DecisionResult.Refused)
        }
        assertTrue(decisionHttpFailure(403, SIGN_IN_AGAIN, at) is DecisionResult.Refused)
    }

    @Test fun unexpectedResponsesAndStaleResultsCannotCreateARetry() {
        for (status in listOf(-1, 0, 100, 200, 600)) {
            val sent = sent()
            val result = decisionHttpFailure(status, "not a decoded decision", at)
            assertTrue(result is DecisionResult.Unexpected)
            val state = sent.state.complete(sent.attempt!!, result, at)
            assertNull(state.retry(sent.attempt.command.id, true, at).attempt)
            assertEquals(sent.state, sent.state.complete(sent.attempt.copy(command = sent.attempt.command.copy(session = "old")), result, at))
        }
    }

    @Test fun retryExpiresAfterSevenWholeDaysWithoutExtendingTheOriginalSignature() {
        val sent = sent()
        val queued = sent.state.complete(sent.attempt!!, DecisionResult.Retryable(at), at)
        val id = sent.attempt.command.id
        val last = at.plusSeconds(DECISION_MAX_AGE_SECONDS).plusNanos(999_999_999)
        assertNotNull(queued.retry(id, true, last).attempt)
        val expiredAt = at.plusSeconds(DECISION_MAX_AGE_SECONDS + 1)
        val expired = queued.retry(id, true, expiredAt)
        assertNull(expired.attempt)
        assertEquals(DecisionResult.Expired, expired.state.recent.single().result)
        assertNull(expired.state.retry(id, true, at).attempt)
        val again = expired.state.discard(id).open(item).request(item, item.response(draft)!!, true)
        assertNotNull(again.attempt)
        assertNotEquals(id, again.attempt!!.command.id)
        assertEquals(sent.attempt.command.response, again.attempt.command.response)
        val retry = queued.retry(id, true, at.plusSeconds(1))
        val changed = retry.state.complete(retry.attempt!!, DecisionResult.Retryable(at.plusSeconds(1)), at.plusSeconds(1))
        assertEquals(DecisionPhase.UNEXPECTED, changed.recent.single().phase)
        assertEquals(at, changed.recent.single().signedAt)
        assertNull(changed.retry(id, true, at.plusSeconds(2)).attempt)
    }

    @Test fun alreadyExpiredResultsStopAndAnAcceptedReplayIsStillAccepted() {
        val sent = sent()
        val later = at.plusSeconds(DECISION_MAX_AGE_SECONDS + 1)
        val expired = sent.state.complete(sent.attempt!!, DecisionResult.Retryable(at), later)
        assertEquals(DecisionResult.Expired, expired.recent.single().result)
        assertEquals(DecisionResult.Accepted, sent.state.complete(sent.attempt, DecisionResult.Accepted, later).recent.single().result)
        val future = sent.state.complete(sent.attempt, DecisionResult.Retryable(at.plusSeconds(301)), at)
        assertEquals(DecisionPhase.UNEXPECTED, future.recent.single().phase)
    }

    @Test fun reasonsAreBoundedPrintableTextAndCannotExpandWordsPlaceholders() {
        val reason = DecisionReason.fromNode("\u202E\u0000" + "😀".repeat(600), 409)
        assertEquals(500, reason.text!!.codePointCount(0, reason.text!!.length))
        assertTrue(reason.text!!.startsWith("??"))
        assertEquals(409, reason.status)
        assertNull(DecisionReason.fromNode("\u0085 \t\n").text)
        val words = agency.android.inbox.InboxWords.forLanguage("en")
        assertEquals("The team’s node refused it: {reason}", words.text("decided.refused", "reason" to "{reason}"))
        assertThrows(IllegalArgumentException::class.java) { DecisionReason.fromNode("reason", 999) }
    }
}
