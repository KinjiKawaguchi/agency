package agency.android.app.desk

import agency.android.client.reading.Reading

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.app.decisions.*
import agency.android.app.enrollment.*
import agency.android.app.signing.*
import agency.android.client.node.*
import agency.android.inbox.InboxRead
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class HostCredentialRecoveryTest {
    private val dispatcher = StandardTestDispatcher()
    private val node = FakeNode()
    private val fixture = OutboxFixture()
    private val store = MemoryDecisionStore().apply { entries = listOf(fixture.kept) }
    private val admission = RecoverableAdmission(node)
    private val keys = FakeKeys()
    private val signing = SigningFixture()
    private val factory = HostDecisionFactory(store, keys, signing.keys, DecisionAuthentication { signature, _ -> signature },
        { true }, {}, fixture.clock, dispatcher)
    private val model = HostModel(admission, Enrollment(keys), dispatcher, factory)

    @Before fun mainDispatcher() { Dispatchers.setMain(dispatcher) }
    @After fun resetDispatcher() { model.disconnect(); Dispatchers.resetMain() }

    @Test fun repeatedRetryDoesNotForgetCredentialOrWaitingDecisions() = runTest(dispatcher) {
        model.connect(fixture.scope.origin)
        advanceUntilIdle()
        assertEquals(HostProblem.KEPT_SIGN_IN, model.state.value.problem)
        assertEquals(fixture.scope.origin, model.state.value.recoveryAddress)
        model.retryCredential()
        advanceUntilIdle()
        assertEquals(2, admission.opens)
        assertEquals(0, admission.removals)
        assertEquals(listOf(fixture.kept), store.entries)
        admission.unavailable = false
        model.retryCredential()
        advanceUntilIdle()
        assertEquals(0, admission.removals)
        assertTrue(model.state.value.read is Reading.Complete)
        assertEquals(fixture.scope.origin, model.state.value.address)
        assertNull(model.state.value.recoveryAddress)
        assertTrue(node.sent.isEmpty())
    }

    @Test fun unreadableAccountRequiresConfirmationAndCancelPreservesEverything() = runTest(dispatcher) {
        model.connect(fixture.scope.origin)
        advanceUntilIdle()
        model.departure.request()
        advanceUntilIdle()
        assertEquals(DisconnectPrompt.Confirm(DisconnectSnapshot(null)), model.departure.state.value)
        model.departure.cancel()
        assertEquals(0, admission.removals)
        assertEquals(listOf(fixture.kept), store.entries)
        model.departure.request()
        advanceUntilIdle()
        model.departure.confirm()
        advanceUntilIdle()
        assertEquals(1, admission.removals)
        assertTrue(store.entries.isEmpty())
        assertEquals(HostState(), model.state.value)
    }

    @Test fun cleanupRemainsVisibleUntilRemovalCompletesAndFailureBlocksANewSignIn() = runTest(dispatcher) {
        model.connect(fixture.scope.origin)
        advanceUntilIdle()
        val release = CompletableDeferred<Unit>()
        admission.removing = { release.await() }
        model.departure.request()
        runCurrent()
        model.departure.confirm()
        runCurrent()
        assertTrue(model.state.value.disconnecting)
        assertEquals(listOf(fixture.kept), store.entries)
        release.complete(Unit)
        store.fail = true
        advanceUntilIdle()
        assertEquals(HostProblem.SAVED_DECISIONS, model.state.value.problem)
        model.connect(fixture.scope.origin)
        advanceUntilIdle()
        assertEquals(1, admission.opens)
        assertEquals(listOf(fixture.kept), store.entries)
        store.fail = false
    }

    @Test fun connectedCredentialFailureHasRecoveryWithoutForgettingTheSession() = runTest(dispatcher) {
        admission.unavailable = false
        model.connect(fixture.scope.origin)
        advanceUntilIdle()
        node.onInbox = { throw CredentialUnavailable() }
        model.refresh()
        advanceUntilIdle()
        assertEquals(HostProblem.KEPT_SIGN_IN, model.state.value.problem)
        assertEquals(fixture.scope.origin, model.state.value.recoveryAddress)
        node.onInbox = null
        model.retryCredential()
        advanceUntilIdle()
        assertTrue(model.state.value.read is Reading.Complete)
        assertNull(model.state.value.recoveryAddress)
        assertEquals(0, admission.removals)
    }

    @Test fun admittedDisconnectDoesNotDiscardAnUncountedAccountAtTheSameHome() = runTest(dispatcher) {
        admission.unavailable = false
        model.connect(fixture.scope.origin)
        advanceUntilIdle()
        val other = fixture.kept.copy(account = "bob")
        store.entries = listOf(other)
        model.departure.request()
        advanceUntilIdle()
        assertEquals(listOf(other), store.entries)
        assertNull(model.state.value.address)
    }

    @Test fun unsupportedAdmissionIsNotMisrepresentedAsAKeptCredentialFailure() {
        assertEquals(HostProblem.SIGN_IN, hostProblem(AdmissionUnavailable()))
        assertEquals(HostProblem.KEPT_SIGN_IN, hostProblem(CredentialUnavailable()))
    }
}

private class RecoverableAdmission(private val node: HomeNode) : Admission {
    var unavailable = true
    var opens = 0
    var removals = 0
    var removing: suspend () -> Unit = {}
    override suspend fun open(address: NodeAddress): HomeNode {
        opens++
        if (unavailable) throw CredentialUnavailable()
        return node
    }
    override suspend fun forget(address: NodeAddress) { removing(); removals++ }
}
