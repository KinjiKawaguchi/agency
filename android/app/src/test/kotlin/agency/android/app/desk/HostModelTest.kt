package agency.android.app.desk

import agency.android.client.reading.Reading
import agency.android.app.*
import agency.android.app.admission.Admission
import agency.android.app.enrollment.Enrollment
import agency.android.client.inbox.RequestKey
import agency.android.inbox.*
import agency.android.inbox.item.ItemDraft
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class HostModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val node = FakeNode()
    private val keys = FakeKeys()
    private var admissions = 0
    private val model = HostModel(Admission { admissions++; node }, Enrollment(keys), dispatcher)

    @Before fun mainDispatcher() { Dispatchers.setMain(dispatcher) }
    @After fun resetDispatcher() { model.disconnect(); Dispatchers.resetMain() }

    @Test fun coldStartIsOfflineAndUnpairedUntilConnect() = runTest(dispatcher) {
        runCurrent()
        assertNull(model.state.value.address)
        assertEquals(0, admissions)
        assertEquals(0, node.reads)
        assertEquals(0, keys.reads)
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        assertTrue(model.state.value.read is Reading.Complete)
        assertTrue(keys.created.isEmpty())
    }

    @Test fun disconnectAndAccountChangeDiscardSelectionDraftsAndEnrollment() = runTest(dispatcher) {
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        val entry = node.snapshot.entries().first { it.request != null }
        model.open(entry)
        val key = RequestKey(entry.org, entry.team!!, entry.request!!.id)
        model.draftChanged(ItemDraft(key, text = "Account-private draft"))
        assertEquals(1, model.state.value.drafts.size)
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(account = node.snapshot.me.account.copy(id = "bob")))
        model.refresh()
        advanceUntilIdle()
        assertEquals(HostProblem.ACCOUNT_CHANGED, model.state.value.problem)
        assertNull(model.state.value.address)
        assertNull(model.state.value.selected)
        assertTrue(model.state.value.drafts.isEmpty())
        assertNull(model.state.value.enrollment)
    }

    @Test fun aReadThatBecomesAGuestClearsTheOwnerSessionEvenWithTheSameAccountId() = runTest(dispatcher) {
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        val entry = node.snapshot.entries().first { it.request != null }
        model.open(entry)
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(isGuest = true))
        model.refresh()
        advanceUntilIdle()
        assertEquals(HostProblem.ACCOUNT_CHANGED, model.state.value.problem)
        assertNull(model.state.value.address)
        assertNull(model.state.value.selected)
    }

    @Test fun cancellationAfterAReadCannotRestoreADisconnectedAccount() = runTest(dispatcher) {
        node.onInbox = model::disconnect
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        assertEquals(HostState(), model.state.value)
        assertEquals(0, keys.reads)
    }

    @Test fun cancellationDuringEnrollmentDoesNotCreateOrSendAKey() = runTest(dispatcher) {
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        node.onInbox = model::disconnect
        model.requestDevice("Android")
        advanceUntilIdle()
        assertEquals(HostState(), model.state.value)
        assertTrue(keys.created.isEmpty())
        assertEquals(0, node.requests)
    }

    @Test fun aGuestHasNoPairingToReadNotAnAnsweredOne() = runTest(dispatcher) {
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(isGuest = true))
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        assertTrue(model.state.value.read is Reading.Complete)
        assertNull("no pairing applies to a guest", model.state.value.enrollment)
    }

    @Test fun keyFailureKeepsTheReadOnlyInboxAndReportsFailure() = runTest(dispatcher) {
        model.connect("http://127.0.0.1:4700")
        advanceUntilIdle()
        keys.fail = true
        model.requestDevice("Android")
        advanceUntilIdle()
        assertTrue(model.state.value.read is Reading.Complete)
        assertEquals(HostProblem.HARDWARE, model.state.value.enrollment?.hostProblem)
        assertEquals(0, node.requests)
    }
}
