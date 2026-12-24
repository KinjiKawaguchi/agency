package agency.android.app.decisions

import agency.android.app.*
import agency.android.app.enrollment.*
import agency.android.app.desk.*
import agency.android.app.signing.*
import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.pairing.*
import agency.android.inbox.decision.*
import agency.android.inbox.item.*
import java.time.Clock
import java.time.ZoneOffset
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class HostDecisionsTest {
    private class Fixture {
        val signing = SigningFixture()
        val node = FakeNode().apply {
            snapshot = snapshot.copy(teams = snapshot.teams.map { it.copy(view = it.view.copy(requests = listOf(signing.item.request)),
                mine = listOf(signing.item.request.id)) })
            devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", signing.publicKey, "Android app")))), emptyList())
        }
        val keys = FakeKeys().apply { existing = PairingIdentity(signing.publicKey, "local-id", "pairing-code") }
        val store = MemoryDecisionStore()
        var prompts = emptyList<SigningConfirmation>()
        var authenticate: suspend () -> Boolean = { true }
        var current = true
        var problems = emptyList<Exception>()
        fun host(jobs: CoroutineScope, dispatcher: CoroutineDispatcher) = HostDecisions(node, signing.context.scope, jobs,
            store, keys, signing.keys, DecisionAuthentication { signature, prompt ->
                prompts = prompts + prompt
                if (authenticate()) signature else null
            }, false, {}, { current }, { problems = problems + it }, Clock.fixed(node.now, ZoneOffset.UTC), dispatcher)
        fun decide(host: HostDecisions) {
            val item = checkNotNull(node.snapshot.requestItem(signing.item.key))
            val draft = ItemDraft(item.key, "yes", "  My complete comment  ")
            host.session.change(host.session.state.open(item).edit(item, draft))
            host.session.apply(host.session.state.request(item, checkNotNull(item.response(draft)), true))
        }
    }

    @Test fun aDecisionAwaitingSubmissionRequiresConsentBeforeLeaving() = runTest {
        val f = Fixture()
        // Keep submission queued while the UI scope inspects the pending row.
        val submissions = TestCoroutineScheduler()
        val jobs = CoroutineScope(SupervisorJob() + StandardTestDispatcher(submissions))
        try {
            val host = f.host(jobs, StandardTestDispatcher(testScheduler))
            host.restore(); host.refresh(f.node.snapshot)
            f.decide(host)
            val row = host.session.state.recent.single()
            assertNull(row.result)
            assertTrue(f.store.entries.isEmpty()); assertTrue(f.prompts.isEmpty())
            var leaves = 0
            val guard = DisconnectGuard(backgroundScope, { report ->
                host.inspectDisconnect { ids -> report(DisconnectSnapshot(ids, emptySet(), emptySet())) }
            }, { f.current = false; jobs.cancel(); leaves++ })
            guard.request(); runCurrent()
            assertEquals(0, leaves); assertTrue(f.current)
            val shown = guard.state.value!!.snapshot!!
            assertEquals(1, shown.count)
            assertEquals(setOf(row.command.id), shown.ids)
            guard.confirm(); runCurrent()
            assertEquals(1, leaves); assertFalse(f.current)
            submissions.runCurrent()
            assertTrue(f.store.entries.isEmpty()); assertTrue(f.prompts.isEmpty()); assertTrue(f.node.sent.isEmpty())
        } finally { jobs.cancel() }
    }

    @Test fun signsOncePersistsBeforePostAndRetriesExactDocumentAfterRestart() = runTest {
        val f = Fixture()
        val dispatcher = StandardTestDispatcher(testScheduler)
        val first = f.host(backgroundScope, dispatcher)
        first.restore(); first.refresh(f.node.snapshot)
        assertEquals(setOf("acme"), first.readyOrgs)
        f.node.send = {
            assertEquals(1, f.store.entries.size)
            throw NodeFailure(Failure.TRANSPORT)
        }
        f.decide(first); runCurrent()
        assertEquals(1, f.prompts.size)
        assertEquals("My complete comment", f.prompts.single().comment)
        val original = f.store.entries.single().document
        assertTrue(first.session.state.recent.single().result is DecisionResult.Retryable)
        val second = f.host(backgroundScope, dispatcher)
        second.restore(); second.refresh(f.node.snapshot)
        assertNotEquals(first.session.state.session, second.session.state.session)
        f.node.send = { assertEquals(original, f.store.entries.single().document); DecisionReply(202, null) }
        second.session.retry(second.session.state.recent.single().command.id, true); runCurrent()
        assertEquals(1, f.prompts.size)
        assertEquals(2, f.node.sent.size)
        assertTrue(f.store.entries.isEmpty())
        assertEquals(DecisionResult.Accepted, second.session.state.recent.single().result)
    }

    @Test fun aDecisionThatDidNotReachTheNodeIsSentAgainByItselfAfterTheWebsWaits() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        var times = emptyList<Long>()
        f.node.send = { times = times + testScheduler.currentTime; throw NodeFailure(Failure.TRANSPORT) }
        f.decide(host); runCurrent()
        advanceTimeBy(680_001); runCurrent()
        assertEquals(listOf(0L, 5_000L, 20_000L, 80_000L, 380_000L, 680_000L), times)
        // The same signed decision each time: signed once, kept once.
        assertEquals(1, f.prompts.size)
        assertEquals(1, f.store.entries.size)
        f.node.send = { DecisionReply(202, null) }
        advanceTimeBy(300_001); runCurrent()
        assertEquals(DecisionResult.Accepted, host.session.state.recent.single().result)
        assertTrue(f.store.entries.isEmpty())
        advanceTimeBy(3_600_000); runCurrent()
        assertEquals(7, f.node.sent.size)
    }

    @Test fun aRetryAfterLongerThanTheStepIsWaitedOutUpToAnHour() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        var times = emptyList<Long>()
        f.node.send = { times = times + testScheduler.currentTime; DecisionReply(503, "busy", 7_200) }
        f.decide(host); runCurrent()
        advanceTimeBy(3_599_999); runCurrent()
        assertEquals(listOf(0L), times)
        advanceTimeBy(1); runCurrent()
        assertEquals(listOf(0L, 3_600_000L), times)
    }

    @Test fun aDecisionWaitingForTheSignInOrForItsOrgIsNotSentByItself() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        f.node.send = { DecisionReply(401, null) }
        f.decide(host); runCurrent()
        advanceTimeBy(3_600_000); runCurrent()
        assertEquals(1, f.node.sent.size)

        val g = Fixture()
        val other = g.host(backgroundScope, StandardTestDispatcher(testScheduler))
        other.restore(); other.refresh(g.node.snapshot)
        g.node.send = { throw NodeFailure(Failure.TRANSPORT) }
        g.decide(other); runCurrent()
        other.unavailable()
        advanceTimeBy(3_600_000); runCurrent()
        assertEquals(1, g.node.sent.size)
        // Once its org is read again, the decision is tried at its time (the clock here stands still at the first try's).
        g.node.send = { DecisionReply(202, null) }
        other.refresh(g.node.snapshot); advanceTimeBy(5_001); runCurrent()
        assertEquals(2, g.node.sent.size)
        assertEquals(DecisionResult.Accepted, other.session.state.recent.single().result)
    }

    @Test fun bothSignInPathsWaitForAFreshSameAccountReadAndKeepTheSignature() = runTest {
        for (reply in listOf(DecisionReply(302, null), DecisionReply(401,
            "sign in again: this sign-in was made with a key the provider does not publish"))) {
            val f = Fixture()
            val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
            host.restore(); host.refresh(f.node.snapshot)
            f.node.send = { reply }
            f.decide(host); runCurrent()
            val id = host.session.state.recent.single().command.id
            assertEquals(RetryKind.SIGN_IN, (host.session.state.recent.single().result as DecisionResult.Retryable).kind)
            host.session.retry(id, true); runCurrent()
            assertEquals(1, f.node.sent.size)
            val different = f.node.snapshot.copy(me = f.node.snapshot.me.copy(account = Account("other", "Other")))
            try { host.refresh(different); fail("A different account resumed a decision") } catch (_: AccountChanged) { }
            assertEquals(1, f.node.sent.size)
            val original = f.store.entries.single().document
            f.node.send = { assertEquals(original, f.store.entries.single().document); DecisionReply(202, null) }
            host.refresh(f.node.snapshot); runCurrent()
            assertEquals(2, f.node.sent.size)
            assertEquals(1, f.prompts.size)
        }
    }

    @Test fun refusalKeepsReaderReasonAndDiscardRemovesDurableDataBeforeReopening() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        f.node.send = { DecisionReply(409, "This request is closed.") }
        f.decide(host); runCurrent()
        val entry = host.session.state.recent.single()
        assertEquals("This request is closed.", (entry.result as DecisionResult.Refused).reason.text)
        host.session.retry(entry.command.id, true); runCurrent()
        assertEquals(1, f.node.sent.size)
        f.store.fail = true
        host.session.discard(entry.command.id); runCurrent()
        assertEquals(1, host.session.state.recent.size)
        assertEquals(1, f.store.entries.size)
        f.store.fail = false
        // A storage failure stops this controller. A fresh connection can perform the durable discard.
        val restored = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        restored.restore()
        restored.session.discard(restored.session.state.recent.single().command.id); runCurrent()
        assertTrue(f.store.entries.isEmpty())
        assertTrue(restored.session.state.recent.isEmpty())
        assertEquals(entry.draft, restored.session.state.draft(entry.item))
    }

    @Test fun cancelledAuthenticationSendsNothingAndRestoresTheOriginalDraft() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        f.authenticate = { false }
        f.decide(host); runCurrent()
        assertTrue(f.store.entries.isEmpty())
        assertTrue(f.node.sent.isEmpty())
        assertTrue(host.session.state.recent.isEmpty())
        assertEquals(f.signing.item.key, host.session.state.selected)
        assertEquals("  My complete comment  ", host.session.state.draft(f.signing.item).text)
        assertTrue(f.problems.single() is DecisionSigningUnavailable)
    }

    @Test fun ownerCancellingThePromptDoesNotClaimHardwareFailureOrKeepARecord() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        f.authenticate = { throw DecisionSigningCancelled() }
        f.decide(host); runCurrent()
        assertTrue(f.store.entries.isEmpty()); assertTrue(f.node.sent.isEmpty())
        assertTrue(host.session.state.recent.isEmpty()); assertTrue(f.problems.isEmpty())
        assertEquals(setOf("acme"), host.readyOrgs)
    }

    @Test fun revokedSignerAndChangedAccountCannotSendARetainedDecision() = runTest {
        for (change in listOf("signer", "account", "key", "id")) {
            val f = Fixture()
            val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
            host.restore(); host.refresh(f.node.snapshot)
            f.node.send = { throw NodeFailure(Failure.TRANSPORT) }
            f.decide(host); runCurrent()
            when (change) {
                "signer" -> f.node.devices = DeviceList(emptyList(), emptyList())
                "id" -> f.node.devices = f.node.devices.copy(orgs = listOf(OrgDevices("acme", listOf(Device("another-id", f.signing.publicKey, "Other")))))
                "account" -> f.node.snapshot = f.node.snapshot.copy(me = f.node.snapshot.me.copy(account = Account("other", "Other")))
                else -> f.keys.existing = f.keys.existing!!.copy(publicKey = "different")
            }
            host.session.retry(host.session.state.recent.single().command.id, true); runCurrent()
            assertEquals(1, f.node.sent.size)
            assertEquals(1, f.prompts.size)
            assertEquals(1, f.store.entries.size)
        }
    }

    @Test fun answersHeldWhenTheirSignerIsReplacedGoAwayAndTheOrgStaysReady() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        f.node.send = { throw NodeFailure(Failure.TRANSPORT) }
        val item = checkNotNull(f.node.snapshot.requestItem(f.signing.item.key))
        for (isComment in listOf(true, false)) {
            val draft = ItemDraft(item.key, "yes", "Words")
            host.session.change(host.session.state.open(item).edit(item, draft))
            host.session.apply(host.session.state.request(item, checkNotNull(item.response(draft, commentOnly = isComment)), true))
            runCurrent()
        }
        assertEquals(2, f.store.entries.size)
        assertEquals(1, f.node.sent.size)
        f.node.devices = f.node.devices.copy(orgs = listOf(OrgDevices("acme", listOf(Device("another-id", f.signing.publicKey, "Other")))))
        host.refresh(f.node.snapshot); runCurrent()
        assertTrue(host.session.state.recent.isEmpty())
        assertEquals(setOf("acme"), host.readyOrgs)
        assertEquals(emptyList<Exception>(), f.problems)
        assertEquals(1, f.node.sent.size)
    }

    @Test fun aChangedExplanationBeforeSigningAndDisconnectedPromptNeverSend() = runTest {
        val f = Fixture()
        val host = f.host(backgroundScope, StandardTestDispatcher(testScheduler))
        host.restore(); host.refresh(f.node.snapshot)
        f.decide(host)
        f.node.snapshot = f.node.snapshot.copy(teams = f.node.snapshot.teams.map { it.copy(view = it.view.copy(
            requests = it.view.requests.map { request -> request.copy(context = "Changed explanation") })) })
        runCurrent()
        assertTrue(f.prompts.isEmpty()); assertTrue(f.store.entries.isEmpty()); assertTrue(f.node.sent.isEmpty())
        val second = Fixture()
        val disconnected = second.host(backgroundScope, StandardTestDispatcher(testScheduler))
        disconnected.restore(); disconnected.refresh(second.node.snapshot)
        second.authenticate = { second.current = false; true }
        second.decide(disconnected); runCurrent()
        assertEquals(1, second.prompts.size)
        assertTrue(second.store.entries.isEmpty()); assertTrue(second.node.sent.isEmpty())
    }
}
