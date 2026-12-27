package agency.android.app.desk

import agency.android.client.reading.Reading
import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.Enrollment
import agency.android.client.node.*
import agency.android.inbox.*
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class AdmissionLifecycleTest {
    private val dispatcher = StandardTestDispatcher()
    private val node = FakeNode()
    private var openings = 0
    private var forgotten = emptyList<String>()
    private var opening: suspend () -> Unit = {}
    private val admission = object : Admission {
        override suspend fun open(address: NodeAddress): HomeNode { openings++; opening(); return node }
        override suspend fun forget(address: NodeAddress) { forgotten = forgotten + address.origin }
    }
    private val model = HostModel(admission, Enrollment(FakeKeys()), dispatcher)
    private val origin = "https://example.test"

    @Before fun prepare() { Dispatchers.setMain(dispatcher) }
    @After fun finish() { model.disconnect(); Dispatchers.resetMain() }

    @Test fun refreshRenewsAdmissionWithoutDiscardingTheSession() = runTest(dispatcher) {
        model.connect(origin); advanceUntilIdle()
        val entry = node.snapshot.entries().first()
        model.open(entry)
        node.onInbox = { throw NodeFailure(Failure.NOT_ADMITTED) }
        opening = { node.onInbox = null }
        model.refresh(); advanceUntilIdle()
        assertEquals(2, openings)
        assertTrue(model.state.value.read is Reading.Complete)
        assertEquals(entry.key, model.state.value.selected)
        assertTrue(forgotten.isEmpty())
    }

    @Test fun expiredSignInKeepsTheSessionAndNeverOffersDiscard() = runTest(dispatcher) {
        model.connect(origin); advanceUntilIdle()
        val entry = node.snapshot.entries().first()
        model.open(entry)
        node.onInbox = { throw NodeFailure(Failure.NOT_ADMITTED) }
        opening = { throw NodeFailure(Failure.NOT_ADMITTED) }
        model.refresh(); advanceUntilIdle()
        assertEquals(2, openings)
        assertEquals(origin, model.state.value.address)
        assertEquals(entry.key, model.state.value.selected)
        assertNotNull((model.state.value.read as Reading.Complete).refreshFailed)
        assertNotNull(model.state.value.readProblem)
        assertTrue(forgotten.isEmpty())
        assertNull(model.departure.state.value)
    }

    @Test fun unrelatedReadFailureDoesNotLaunchSignIn() = runTest(dispatcher) {
        model.connect(origin); advanceUntilIdle()
        node.onInbox = { throw NodeFailure(Failure.TRANSPORT) }
        model.refresh(); advanceUntilIdle()
        assertEquals(1, openings)
        // What was read stays, and says that it could not be read again.
        assertNotNull((model.state.value.read as Reading.Complete).refreshFailed)
        assertEquals(HostProblem.CONNECTION, model.state.value.readProblem)
        assertNull(model.state.value.problem)
        assertTrue(forgotten.isEmpty())
    }

    @Test fun aReadThatSucceedsAgainTakesTheFailureAway() = runTest(dispatcher) {
        model.connect(origin); advanceUntilIdle()
        node.onInbox = { throw NodeFailure(Failure.TRANSPORT) }
        model.readAgain(); advanceUntilIdle()
        assertEquals(HostProblem.CONNECTION, model.state.value.readProblem)
        assertFalse(model.state.value.isReadAsked)
        node.onInbox = null
        model.readAgain(); advanceUntilIdle()
        assertNull(model.state.value.readProblem)
        assertNull((model.state.value.read as Reading.Complete).refreshFailed)
    }

    @Test fun askingAgainWhileAReadIsUnderWayReadsOnce() = runTest(dispatcher) {
        model.connect(origin); advanceUntilIdle()
        val before = node.reads
        model.readOnReturn(); model.readOnReturn(); model.readAgain(); model.readAgain()
        assertTrue(model.state.value.isReadAsked)
        advanceUntilIdle()
        assertEquals(before + 1, node.reads)
        assertFalse(model.state.value.isReadAsked)
    }

    @Test fun disconnectWaitsForPendingAdmissionBeforeDeletingItsCredential() = runTest(dispatcher) {
        val finish = CompletableDeferred<Unit>()
        var events = emptyList<String>()
        opening = {
            try { awaitCancellation() }
            finally { withContext(NonCancellable) { finish.await(); events = events + "finished" } }
        }
        model.connect(origin); runCurrent()
        model.disconnect(); runCurrent()
        assertTrue(forgotten.isEmpty())
        finish.complete(Unit); advanceUntilIdle()
        assertEquals(listOf("finished"), events)
        assertEquals(listOf(origin), forgotten)
        assertNull(model.state.value.address)
    }

    @Test fun observedAccountChangeRemovesTheKeptAdmission() = runTest(dispatcher) {
        model.connect(origin); advanceUntilIdle()
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(account = node.snapshot.me.account.copy(id = "bob")))
        model.refresh(); advanceUntilIdle()
        assertEquals(listOf(origin), forgotten)
        assertEquals(HostProblem.ACCOUNT_CHANGED, model.state.value.problem)
    }
}
