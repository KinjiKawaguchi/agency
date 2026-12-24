package agency.android.app.decisions

import agency.android.client.node.*
import agency.android.inbox.decision.*
import java.time.Clock
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DecisionOutboxTest {
    private val fixture = OutboxFixture()
    private val store = MemoryDecisionStore()
    private val dispatcher = StandardTestDispatcher()
    private var active = true
    private var signs = 0
    private var sent = emptyList<String>()
    private var reply = DecisionReply(503, "try later")
    private var now = fixture.at
    private val clock = object : Clock() {
        override fun instant(): Instant = now
        override fun getZone(): ZoneId = ZoneOffset.UTC
        override fun withZone(zone: ZoneId): Clock = this
    }

    @Test fun savePrecedesPostAndRetryReusesOneSignatureAndTimestamp() = runTest(dispatcher) {
        val outbox = controller()
        val first = outbox.submit(fixture.recent) as DecisionResult.Retryable
        assertEquals(fixture.at, first.signedAt)
        assertEquals(fixture.document, store.entries.single().document)
        reply = DecisionReply(202, null)
        assertEquals(DecisionResult.Accepted, outbox.submit(fixture.recent.copy(tries = 2)))
        assertEquals(1, signs)
        assertEquals(listOf(fixture.document, fixture.document), sent)
        assertTrue(store.entries.isEmpty())
        assertEquals(DecisionResult.Accepted, outbox.submit(fixture.recent.copy(tries = 3)))
        assertEquals(2, sent.size)
    }

    @Test fun restartRestoresTheRecordWithoutSigningAgain() = runTest(dispatcher) {
        controller().submit(fixture.recent)
        val restored = controller(session = "new-session")
        val entry = restored.restore().single()
        assertEquals("new-session", entry.command.session)
        reply = DecisionReply(200, null)
        assertEquals(DecisionResult.Accepted, restored.submit(entry.copy(tries = 2)))
        assertEquals(1, signs)
        assertEquals(listOf(fixture.document, fixture.document), sent)
    }

    @Test fun anotherDecisionSavedWhileSigningIsNotOverwritten() = runTest(dispatcher) {
        val arrived = CompletableDeferred<Unit>()
        val finish = CompletableDeferred<Unit>()
        val first = controller(sign = {
            arrived.complete(Unit); finish.await(); SignedDecisionMaterial(fixture.document, fixture.publicKey)
        }, send = { reply })
        val task = async { first.submit(fixture.recent) }
        arrived.await()
        val other = OutboxFixture("r-20260101-000000-ef01")
        controller(sign = { SignedDecisionMaterial(other.document, other.publicKey) }, send = { reply }).submit(other.recent)
        finish.complete(Unit); task.await()
        assertEquals(setOf(fixture.command.id, other.command.id), store.entries.map { it.commandId }.toSet())
    }

    @Test fun unreachableNodeKeepsTheExactEnvelopeForRetry() = runTest(dispatcher) {
        val outbox = controller(send = { throw NodeFailure(Failure.TRANSPORT) })
        val result = outbox.submit(fixture.recent) as DecisionResult.Retryable
        assertEquals(RetryKind.SEND_AGAIN, result.kind)
        assertEquals(fixture.at, result.signedAt)
        assertEquals(fixture.document, store.entries.single().document)
    }

    @Test fun refusalStaysFinalAfterRestartAndKeepsTheNodeReason() = runTest(dispatcher) {
        reply = DecisionReply(409, "already decided")
        assertTrue(controller().submit(fixture.recent) is DecisionResult.Refused)
        val restored = controller()
        val entry = restored.restore().single()
        val result = restored.submit(entry.copy(tries = 2)) as DecisionResult.Refused
        assertEquals("already decided", result.reason.text)
        assertEquals(409, result.reason.status)
        assertEquals(1, signs)
        assertEquals(1, sent.size)
    }

    @Test fun bothSignInPathsStayQueuedUntilExplicitSameScopeResume() = runTest(dispatcher) {
        for (status in listOf(302, 401)) {
            sent = emptyList(); signs = 0
            reply = DecisionReply(status, "sign in again: this sign-in was made with a key the provider does not publish")
            val original = controller()
            assertEquals(RetryKind.SIGN_IN, (original.submit(fixture.recent) as DecisionResult.Retryable).kind)
            val restored = controller()
            val entry = restored.restore().single()
            assertEquals(RetryKind.SIGN_IN, (restored.submit(entry.copy(tries = 2)) as DecisionResult.Retryable).kind)
            assertEquals(1, sent.size)
            reply = DecisionReply(204, null)
            assertEquals(DecisionResult.Accepted, restored.submit(entry.copy(tries = 3), signInCompleted = true))
            assertEquals(1, signs)
            assertEquals(listOf(fixture.document, fixture.document), sent)
            assertTrue(store.entries.isEmpty())
        }
    }

    @Test fun aStorageFailurePreventsPostAndStopsTheSession() = runTest(dispatcher) {
        store.fail = true
        val outbox = controller()
        fails { outbox.submit(fixture.recent) }
        store.fail = false
        fails { outbox.submit(fixture.recent) }
        assertTrue(sent.isEmpty())
        assertTrue(store.entries.isEmpty())
    }

    @Test fun staleScopeAndSessionNeverSignAndDuplicateAttemptsDoNotResend() = runTest(dispatcher) {
        val outbox = controller()
        fails { outbox.submit(fixture.recent.copy(command = fixture.command.copy(session = "other"))) }
        fails { outbox.submit(fixture.recent.copy(command = fixture.command.copy(scope = DecisionScope(fixture.scope.origin, "bob")))) }
        assertEquals(0, signs)
        outbox.submit(fixture.recent)
        outbox.submit(fixture.recent)
        assertEquals(1, signs); assertEquals(1, sent.size)
        active = false
        fails { outbox.submit(fixture.recent.copy(tries = 2)) }
        assertEquals(1, sent.size)
    }

    @Test fun discardCompletesDurablyAndRejectsLateCallbacks() = runTest(dispatcher) {
        val outbox = controller()
        outbox.submit(fixture.recent)
        outbox.discard(fixture.command)
        assertTrue(controller().restore().isEmpty())
        fails { outbox.submit(fixture.recent.copy(tries = 2)) }
        assertEquals(1, signs); assertEquals(1, sent.size)
    }

    @Test fun discardWaitsForAnEarlierTryAndCannotBeUndoneByItsCompletion() = runTest(dispatcher) {
        val arrived = CompletableDeferred<Unit>()
        val finish = CompletableDeferred<Unit>()
        val outbox = controller(send = {
            assertEquals(fixture.document, store.entries.single().document)
            arrived.complete(Unit); finish.await(); DecisionReply(503, null)
        })
        val submission = async { outbox.submit(fixture.recent) }
        arrived.await()
        val discard = async { outbox.discard(fixture.command) }
        runCurrent()
        assertFalse(discard.isCompleted)
        finish.complete(Unit)
        submission.await(); discard.await()
        assertTrue(store.entries.isEmpty())
        fails { outbox.submit(fixture.recent.copy(tries = 2)) }
    }

    @Test fun expiryAndLostAuthorizationNeverPost() = runTest(dispatcher) {
        store.entries = listOf(fixture.kept)
        now = fixture.at.plusSeconds(604801)
        assertEquals(DecisionResult.Expired, controller().submit(fixture.recent.copy(tries = 2)))
        now = fixture.at
        store.entries = listOf(fixture.kept)
        assertTrue(controller(authorized = { false }).submit(fixture.recent.copy(tries = 2)) is DecisionResult.Unexpected)
        store.entries = listOf(fixture.kept)
        assertEquals(DecisionResult.Expired, controller(authorized = { now = fixture.at.plusSeconds(604801); true })
            .submit(fixture.recent.copy(tries = 2)))
        assertEquals(0, signs); assertTrue(sent.isEmpty())
    }

    @Test fun cancellationBeforeSigningCompletesProducesNoRecordOrPost() = runTest(dispatcher) {
        val arrived = CompletableDeferred<Unit>()
        val outbox = controller(sign = { arrived.complete(Unit); awaitCancellation() })
        val job = launch { outbox.submit(fixture.recent) }
        arrived.await(); job.cancelAndJoin()
        assertTrue(store.entries.isEmpty()); assertTrue(sent.isEmpty())
    }

    @Test fun scopeChangeAfterSavingLeavesRecoverableDataButNeverPosts() = runTest(dispatcher) {
        val changingStore = object : DecisionStore by store {
            override fun update(scope: agency.android.app.enrollment.KeyScope, change: (List<KeptDecision>) -> List<KeptDecision>) {
                store.update(scope, change); active = false
            }
        }
        fails { controller(storage = changingStore).submit(fixture.recent) }
        assertEquals(fixture.document, store.entries.single().document)
        assertTrue(sent.isEmpty())
    }

    @Test fun admissionAndNetworkFailuresDuringAuthorizationKeepTheOriginalSignedDecision() = runTest(dispatcher) {
        for (reason in listOf(Failure.NOT_ADMITTED, Failure.TRANSPORT)) {
            store.entries = listOf(fixture.kept)
            val result = controller(authorized = { throw NodeFailure(reason) }).submit(fixture.recent.copy(tries = 2))
            assertTrue(result is DecisionResult.Retryable)
            result as DecisionResult.Retryable
            assertEquals(if (reason == Failure.NOT_ADMITTED) RetryKind.SIGN_IN else RetryKind.SEND_AGAIN, result.kind)
            assertEquals(fixture.at, result.signedAt)
            assertEquals(fixture.document, store.entries.single().document)
            assertEquals(0, signs); assertTrue(sent.isEmpty())
        }
    }

    @Test fun onlyAnInitialRetentionFailureCanClaimTheDecisionWasNotSent() = runTest(dispatcher) {
        store.fail = true
        try { controller().submit(fixture.recent); fail("Write failure must stop delivery") }
        catch (failure: OutboxUnavailable) { assertTrue(failure is DecisionNotKept) }
        assertTrue(sent.isEmpty())
        store.fail = false
        try {
            controller(send = { sent = sent + it.kept.document; store.fail = true; DecisionReply(202, null) })
                .submit(fixture.recent)
            fail("Completion write failure must be reported")
        } catch (failure: OutboxUnavailable) { assertFalse(failure is DecisionNotKept) }
        assertEquals(1, sent.size)
    }

    @Test fun disconnectInspectionWaitsForDeliveryAndInvalidatesBeforeAnotherAttemptCanStart() = runTest(dispatcher) {
        val started = CompletableDeferred<Unit>()
        val finish = CompletableDeferred<Unit>()
        val outbox = controller(send = { started.complete(Unit); finish.await(); DecisionReply(202, null) })
        val sending = async { outbox.submit(fixture.recent) }
        started.await()
        var inspected = false
        val inspection = launch {
            outbox.inspectDisconnect { ids ->
                assertEquals(emptySet<String>(), ids)
                inspected = true
                active = false
            }
        }
        runCurrent(); assertFalse(inspected)
        finish.complete(Unit); sending.await(); inspection.join()
        assertTrue(inspected)
        fails { outbox.submit(fixture.recent.copy(tries = 2)) }
        assertEquals(1, signs)
    }

    /** A second decision on a request, with a signature of its own, over one controller that posts each document as `replies` says. */
    private fun answering(vararg decisions: OutboxFixture, replies: (String) -> DecisionReply) = DecisionOutbox(
        fixture.scope, fixture.session, store, { active }, { true },
        { entry -> val of = decisions.single { it.command.id == entry.command.id }; SignedDecisionMaterial(of.document, of.publicKey) },
        { checked -> sent = sent + checked.kept.document; replies(checked.kept.document) }, clock, dispatcher,
    )

    @Test fun anAnswerWaitsForTheOneKeptBeforeItOnItsRequestAndGoesOnceThatIsTaken() = runTest(dispatcher) {
        val comment = OutboxFixture()
        val decision = OutboxFixture()
        val elsewhere = OutboxFixture("r-20260101-000000-ef01")
        var status = 503
        val outbox = answering(comment, decision, elsewhere) { DecisionReply(if (it == comment.document) status else 202, null) }
        assertTrue(outbox.submit(comment.recent) is DecisionResult.Retryable)
        val held = async { outbox.submit(decision.recent) }
        runCurrent()
        assertFalse(held.isCompleted)
        assertEquals("the held one is signed and kept", 2, store.entries.size)
        assertEquals(DecisionResult.Accepted, outbox.submit(elsewhere.recent))
        assertEquals(listOf(comment.document, elsewhere.document), sent)
        status = 202
        assertEquals(DecisionResult.Accepted, outbox.submit(comment.recent.copy(tries = 2)))
        runCurrent()
        assertTrue("it goes as soon as the one ahead is taken", held.isCompleted)
        assertEquals(DecisionResult.Accepted, held.await())
        assertEquals(listOf(comment.document, elsewhere.document, comment.document, decision.document), sent)
        assertTrue(store.entries.isEmpty())
    }

    @Test fun aRefusedAnswerHoldsNothing() = runTest(dispatcher) {
        val comment = OutboxFixture()
        val decision = OutboxFixture()
        val outbox = answering(comment, decision) { DecisionReply(if (it == comment.document) 409 else 202, "closed") }
        assertTrue(outbox.submit(comment.recent) is DecisionResult.Refused)
        assertEquals(DecisionResult.Accepted, outbox.submit(decision.recent))
    }

    @Test fun aHeldAnswerGoesOnceTheOneAheadIsDiscardedOrTooOld() = runTest(dispatcher) {
        for (isDiscarded in listOf(true, false)) {
            store.entries = emptyList(); sent = emptyList(); now = fixture.at
            val comment = OutboxFixture()
            // Signed a little later, so that it is still in time when the one ahead is not.
            val decision = OutboxFixture(at = fixture.at.plusSeconds(10))
            val outbox = answering(comment, decision) { DecisionReply(if (it == comment.document) 503 else 202, null) }
            outbox.submit(comment.recent)
            val held = async { outbox.submit(decision.recent) }
            runCurrent()
            assertFalse(held.isCompleted)
            if (isDiscarded) outbox.discard(comment.command) else now = fixture.at.plusSeconds(604801)
            assertEquals(DecisionResult.Accepted, held.await())
            assertEquals(listOf(comment.document, decision.document), sent)
        }
    }

    @Test fun aHeldAnswerWhoseKeyIsNoLongerPairedEndsWithoutAProblem() = runTest(dispatcher) {
        val comment = OutboxFixture()
        val decision = OutboxFixture()
        val outbox = answering(comment, decision) { DecisionReply(503, null) }
        outbox.submit(comment.recent)
        val held = async { outbox.submit(decision.recent) }
        runCurrent()
        assertEquals(2, outbox.removeUnpaired(emptyMap()).size)
        runCurrent()
        assertTrue(held.isCancelled)
        assertTrue(store.entries.isEmpty())
    }

    private fun controller(session: String = fixture.session, storage: DecisionStore = store,
        authorized: suspend (CheckedDecision) -> Boolean = { true },
        sign: suspend (RecentDecision) -> SignedDecisionMaterial = { signs++; SignedDecisionMaterial(fixture.document, fixture.publicKey) },
        send: suspend (CheckedDecision) -> DecisionReply = {
            assertEquals(it.kept.document, store.entries.single().document)
            sent = sent + it.kept.document; reply
        }): DecisionOutbox = DecisionOutbox(fixture.scope, session, storage, { active }, authorized, sign, send, clock, dispatcher)

    private suspend fun fails(block: suspend () -> Unit) {
        try { block(); fail("Expected the operation to be refused") }
        catch (_: IllegalArgumentException) { }
        catch (_: OutboxUnavailable) { }
    }
}
