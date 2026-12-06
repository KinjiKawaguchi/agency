package agency.android.app.decisions

import agency.android.app.*
import agency.android.app.admission.Admission
import agency.android.app.desk.*
import agency.android.app.enrollment.*
import agency.android.app.signing.*
import agency.android.client.pairing.*
import agency.android.inbox.item.*
import java.io.File
import java.time.Clock
import java.time.ZoneOffset
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class DecisionRetentionTest {
    @get:Rule val temporary = TemporaryFolder()
    private val dispatcher = StandardTestDispatcher()
    private val fixture = OutboxFixture()
    private val directory get() = File(temporary.root, "decisions")
    private val file get() = File(directory, outboxFileName(fixture.scope))
    private val store get() = FileDecisionStore(directory, clock = fixture.clock, syncDirectory = {})
    private val keys = FakeKeys().apply { existing = PairingIdentity(fixture.publicKey, "local-id", "pairing-code") }
    // An answer the app cannot read (1xx) leaves the kept decision unconfirmed: still kept and counted, and not sent again by itself.
    private val node = FakeNode().apply {
        devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", fixture.publicKey, "Android app")))), emptyList())
        send = { agency.android.client.node.DecisionReply(100, null) }
    }
    private lateinit var model: HostModel

    @Before fun prepare() {
        Dispatchers.setMain(dispatcher)
        val factory = HostDecisionFactory(store, keys, SigningFixture().keys,
            DecisionAuthentication { _, _ -> error("No signing expected") }, { true }, {}, fixture.clock, dispatcher)
        model = HostModel(Admission { node }, Enrollment(keys), dispatcher, factory)
        store.write(fixture.scope, listOf(fixture.kept))
    }

    @After fun finish() {
        model.disconnect()
        dispatcher.scheduler.advanceUntilIdle()
        Dispatchers.resetMain()
    }

    @Test fun deliberateChangeRequiresConsentAndCancelKeepsTheFileAndConnection() = runTest(dispatcher) {
        model.connect(fixture.scope.origin); advanceUntilIdle()
        model.departure.request(); advanceUntilIdle()
        assertEquals(1, (model.departure.state.value as DisconnectPrompt.Confirm).snapshot.count)
        assertTrue(file.exists()); assertEquals(fixture.scope.origin, model.state.value.address)
        model.departure.cancel(); advanceUntilIdle()
        assertTrue(file.exists()); assertEquals(fixture.scope.origin, model.state.value.address)
        model.departure.request(); advanceUntilIdle()
        model.departure.confirm(); advanceUntilIdle()
        assertFalse(file.exists()); assertNull(model.state.value.address)
    }

    @Test fun directConnectAlsoAsksBeforeDeletingTheCurrentScopesDecisions() = runTest(dispatcher) {
        model.connect(fixture.scope.origin); advanceUntilIdle()
        model.connect("http://127.0.0.1:4701"); advanceUntilIdle()
        assertEquals(fixture.scope.origin, model.state.value.address)
        assertTrue(file.exists())
        model.departure.confirm(); advanceUntilIdle()
        assertFalse(file.exists())
        assertEquals("http://127.0.0.1:4701", model.state.value.address)
    }

    @Test fun unreadableStoreWarnsAndExplicitConfirmationCanRemoveItsFile() = runTest(dispatcher) {
        file.writeText("invalid")
        model.connect(fixture.scope.origin); advanceUntilIdle()
        model.departure.request(); advanceUntilIdle()
        assertNull((model.departure.state.value as DisconnectPrompt.Confirm).snapshot.count)
        assertTrue(file.exists())
        model.departure.confirm(); advanceUntilIdle()
        assertFalse(file.exists()); assertNull(model.state.value.address)
    }

    @Test fun explicitDisconnectDeletesTheScopeFileAndReconnectCannotRestoreIt() = runTest(dispatcher) {
        model.connect(fixture.scope.origin); advanceUntilIdle()
        assertEquals(1, model.state.value.decisions!!.session.state.recent.size)
        model.disconnect(); advanceUntilIdle()
        assertFalse(file.exists())
        model.connect(fixture.scope.origin); advanceUntilIdle()
        assertTrue(model.state.value.decisions!!.session.state.recent.isEmpty())
    }

    @Test fun observedAccountChangeDeletesTheOldScopeFile() = runTest(dispatcher) {
        model.connect(fixture.scope.origin); advanceUntilIdle()
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(account = node.snapshot.me.account.copy(id = "bob")))
        model.refresh(); advanceUntilIdle()
        assertEquals(HostProblem.ACCOUNT_CHANGED, model.state.value.problem)
        assertFalse(file.exists())
    }

    @Test fun removedPairingDeletesRetainedDecisionsAndTheirRecentRows() = runTest(dispatcher) {
        model.connect(fixture.scope.origin); advanceUntilIdle()
        node.devices = DeviceList(emptyList(), emptyList())
        model.refresh(); advanceUntilIdle()
        assertFalse(file.exists())
        assertTrue(model.state.value.decisions!!.session.state.recent.isEmpty())
        assertTrue(model.state.value.decisions!!.readyOrgs.isEmpty())
    }

    @Test fun missingLocalKeyDeletesRetainedDecisions() = runTest(dispatcher) {
        model.connect(fixture.scope.origin); advanceUntilIdle()
        keys.existing = null
        model.refresh(); advanceUntilIdle()
        assertFalse(file.exists())
        assertTrue(model.state.value.decisions!!.session.state.recent.isEmpty())
    }

    @Test fun failedDeletionBlocksReconnectUntilCleanupSucceeds() = runTest(dispatcher) {
        model.connect(fixture.scope.origin); advanceUntilIdle()
        file.delete(); file.mkdir()
        val obstruction = File(file, "entry").apply { writeText("not removable as a file") }
        model.disconnect(); advanceUntilIdle()
        assertEquals(HostProblem.SAVED_DECISIONS, model.state.value.problem)
        model.connect(fixture.scope.origin); advanceUntilIdle()
        assertNull(model.state.value.address)
        assertEquals(HostProblem.SAVED_DECISIONS, model.state.value.problem)
        obstruction.delete()
        model.connect(fixture.scope.origin); advanceUntilIdle()
        assertEquals(fixture.scope.origin, model.state.value.address)
        assertFalse(file.exists())
    }

    @Test fun disconnectWaitsForOldWorkBeforeDeletingAndAdmittingAgain() = runTest(dispatcher) {
        store.remove(fixture.scope)
        val signing = SigningFixture()
        keys.existing = PairingIdentity(signing.publicKey, "local-id", "pairing-code")
        node.devices = DeviceList(listOf(OrgDevices("acme", listOf(Device("approved-android", signing.publicKey, "Android app")))), emptyList())
        node.snapshot = node.snapshot.copy(teams = node.snapshot.teams.map { it.copy(
            view = it.view.copy(requests = listOf(signing.item.request)), mine = listOf(signing.item.request.id)) })
        val started = CompletableDeferred<Unit>()
        val finish = CompletableDeferred<Unit>()
        var admissions = 0
        val factory = HostDecisionFactory(store, keys, signing.keys, DecisionAuthentication { _, _ ->
            try { started.complete(Unit); awaitCancellation() }
            finally { withContext(NonCancellable) { finish.await(); store.write(fixture.scope, listOf(fixture.kept)) } }
        }, { false }, {}, fixture.clock, dispatcher)
        model = HostModel(Admission { admissions++; node }, Enrollment(keys), dispatcher, factory)
        model.connect(fixture.scope.origin); advanceUntilIdle()
        val session = model.state.value.decisions!!.session
        val item = checkNotNull(node.snapshot.requestItem(signing.item.key))
        val draft = ItemDraft(item.key, "yes", "Approved")
        session.change(session.state.open(item).edit(item, draft))
        session.apply(session.state.request(item, checkNotNull(item.response(draft)), true))
        started.await()
        model.disconnect(); runCurrent()
        model.connect(fixture.scope.origin); runCurrent()
        assertEquals(1, admissions)
        finish.complete(Unit); advanceUntilIdle()
        assertEquals(2, admissions)
        assertFalse(file.exists())
        assertTrue(model.state.value.decisions!!.session.state.recent.isEmpty())
    }

    @Test fun removalPreservesOtherScopesAndWorksEvenWhenTheOldFileIsCorrupt() {
        val other = fixture.scope.copy(account = "bob")
        store.write(other, listOf(fixture.kept.copy(account = "bob")))
        val otherFile = File(directory, outboxFileName(other))
        val contents = otherFile.readText()
        file.writeText("invalid JSON")
        store.remove(fixture.scope)
        assertFalse(file.exists())
        assertEquals(contents, otherFile.readText())
    }

    @Test fun readsAndWritesPruneEveryExpiredPhaseWithoutRenewingTheOriginalTime() {
        val boundary = fixture.at.plusSeconds(604800).plusMillis(999)
        for (phase in KeptPhase.entries) {
            val atBoundary = FileDecisionStore(directory, clock = Clock.fixed(boundary, ZoneOffset.UTC), syncDirectory = {})
            atBoundary.write(fixture.scope, listOf(fixture.kept.copy(phase = phase)))
            assertEquals(phase != KeptPhase.EXPIRED, file.exists())
            val expired = FileDecisionStore(directory, clock = Clock.fixed(boundary.plusMillis(1), ZoneOffset.UTC), syncDirectory = {})
            assertTrue(expired.read(fixture.scope).isEmpty())
            assertFalse(file.exists())
            expired.write(fixture.scope, listOf(fixture.kept.copy(phase = phase)))
            assertFalse(file.exists())
        }
    }

    @Test fun pruningOneExpiredRecordPreservesFreshRecords() {
        val expired = OutboxFixture().kept.copy(phase = KeptPhase.EXPIRED)
        store.write(fixture.scope, listOf(fixture.kept, expired))
        assertEquals(listOf(fixture.kept), store.read(fixture.scope))
        assertFalse(file.readText().contains(expired.commandId))
    }
}
