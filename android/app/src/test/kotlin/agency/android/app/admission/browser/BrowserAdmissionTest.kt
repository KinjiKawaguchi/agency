package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
@OptIn(ExperimentalCoroutinesApi::class)
class BrowserAdmissionTest {
    private val dispatcher = StandardTestDispatcher()
    private val address = NodeAddress.parse("https://example.test")
    private val callback = "https://example.test/app/callback#code=fixture&state=active"
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val node = FakeNode()
    private var verified = true
    private val policy = AppLinkPolicy("example.test") { verified }
    private var launches: List<String> = emptyList()
    private var exchanges: List<FakeExchange> = emptyList()
    private val admission = BrowserAdmission(policy, lifecycle, {
        FakeExchange(address, callback).also { exchanges = exchanges + it }
    }, { launches = launches + it }, { _, _ -> node }, dispatcher, dispatcher)
    private fun intent(uri: String = callback) = Intent(Intent.ACTION_VIEW, Uri.parse(uri))

    @Test fun verifiedViewCompletesOnceAndKeepsOnlyAFreshlyAdmittedAccount() = runTest(dispatcher) {
        val opening = async { admission.open(address) }
        runCurrent()
        assertEquals(1, launches.size)
        assertNull(store.read(address))
        assertTrue(admission.acceptCallback(intent()))
        assertFalse(admission.acceptCallback(intent()))
        val active = opening.await()
        assertEquals("alice", store.read(address)!!.account)
        assertEquals("fixture.token", store.read(address)!!.token)
        assertEquals(1, exchanges.single().completions)
        assertTrue(exchanges.single().cancelled)
        assertSame(active, admission.open(address))
        assertEquals(1, launches.size)
    }

    @Test fun failedCredentialRetentionKeepsItsRecoveryOutcome() = runTest(dispatcher) {
        store.failWrite = true
        val opening = async { runCatching { admission.open(address) } }
        runCurrent()
        assertTrue(admission.acceptCallback(intent()))
        assertTrue(opening.await().exceptionOrNull() is CredentialUnavailable)
        assertNull(store.read(address))
        assertFalse(admission.acceptCallback(intent()))
    }

    @Test fun unrelatedExplicitIntentsAndUnverifiedLinksNeverStartRedemption() = runTest(dispatcher) {
        val opening = async { admission.open(address) }
        runCurrent()
        val explicit = intent().setAction(Intent.ACTION_SEND)
            .setComponent(ComponentName("fixture.app", "fixture.app.Callback"))
        assertFalse(admission.acceptCallback(explicit))
        explicit.action = Intent.ACTION_VIEW
        explicit.data = Uri.parse(callback.replace("state=active", "state=unrelated"))
        assertFalse(admission.acceptCallback(explicit))
        verified = false
        assertFalse(admission.acceptCallback(intent()))
        assertEquals(0, exchanges.single().completions)
        verified = true
        admission.acceptCallback(intent())
        opening.await()
    }

    @Test fun noInMemoryAttemptAfterProcessLossCannotRedeemACallback() {
        assertFalse(admission.acceptCallback(intent()))
        assertTrue(exchanges.isEmpty())
        assertTrue(launches.isEmpty())
    }

    @Test fun cancellationWhileValidatingTheAccountCannotKeepTheCredential() = runTest(dispatcher) {
        val opening = async { admission.open(address) }
        node.onInbox = { opening.cancel() }
        runCurrent()
        admission.acceptCallback(intent())
        opening.join()
        assertTrue(opening.isCancelled)
        assertNull(store.read(address))
        assertFalse(admission.acceptCallback(intent()))
        assertTrue(exchanges.single().cancelled)
    }

    @Test fun disconnectInvalidatesPendingCallbacksAndExistingNodeHandles() = runTest(dispatcher) {
        val opening = async { admission.open(address) }
        runCurrent()
        admission.acceptCallback(intent())
        val active = opening.await()
        admission.forget(address)
        assertNull(store.read(address))
        assertThrows(NodeFailure::class.java) { active.inbox() }
        assertFalse(admission.acceptCallback(intent()))
        val pending = async { admission.open(address) }
        runCurrent()
        admission.forget(address)
        pending.join()
        assertTrue(pending.isCancelled)
        assertEquals(0, exchanges.last().completions)
    }

    @Test fun expiredAdmissionCanRenewTheSameHandleWithoutLosingItsAccount() = runTest(dispatcher) {
        store.write(KeptCredential(address, "alice", "old.fixture"))
        val active = admission.open(address)
        assertTrue(launches.isEmpty())
        node.onInbox = { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertThrows(NodeFailure::class.java) { active.inbox() }
        assertNull(store.read(address))
        node.onInbox = null
        val renewed = async { admission.open(address) }
        runCurrent()
        admission.acceptCallback(intent())
        assertSame(active, renewed.await())
        assertEquals("alice", active.inbox().me.account.id)
        assertEquals("fixture.token", store.read(address)!!.token)
    }

    @Test fun anotherAccountCannotReplaceAnExpiredSignIn() = runTest(dispatcher) {
        val opening = async { admission.open(address) }
        runCurrent()
        admission.acceptCallback(intent())
        val active = opening.await()
        node.onInbox = { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertThrows(NodeFailure::class.java) { active.inbox() }
        node.onInbox = null
        node.snapshot = node.snapshot.copy(me = node.snapshot.me.copy(account = node.snapshot.me.account.copy(id = "bob")))
        val renewed = async { runCatching { admission.open(address) } }
        runCurrent()
        admission.acceptCallback(intent())
        assertTrue(renewed.await().exceptionOrNull() is agency.android.app.enrollment.AccountChanged)
        assertNull(store.read(address))
    }

    @Test fun timeoutEndsThePendingAttemptWithASignInFailure() = runTest(dispatcher) {
        val opening = async { runCatching { admission.open(address) } }
        runCurrent()
        advanceTimeBy(10 * 60 * 1000L)
        runCurrent()
        assertTrue(opening.await().exceptionOrNull() is AdmissionUnavailable)
        assertFalse(admission.acceptCallback(intent()))
        assertNull(store.read(address))
    }

    @Test fun wrongOriginResultIsRejectedBeforeReadingOrKeepingAnAccount() = runTest(dispatcher) {
        val opening = async { runCatching { admission.open(address) } }
        runCurrent()
        exchanges.single().resultOrigin = NodeAddress.parse("https://other.example.test")
        admission.acceptCallback(intent())
        assertTrue(opening.await().exceptionOrNull() is AdmissionUnavailable)
        assertEquals(0, node.reads)
        assertNull(store.read(address))
    }

    @Test fun refusedDecisionAdmissionIsRemovedButTheSignInOutcomeIsPreserved() = runTest(dispatcher) {
        for (reply in listOf(DecisionReply(302, null), DecisionReply(401, "SIGN_IN_AGAIN"))) {
            store.write(KeptCredential(address, "alice", "old.fixture"))
            val active = admission.open(address)
            node.send = { reply }
            val submission = SignedDecisionSubmission("""{"body":{"kind":"answer","org":"acme","team":"app"}}""")
            assertSame(reply, active.sendDecision(submission))
            assertNull(store.read(address))
            admission.forget(address)
        }
    }
}

private class FakeExchange(private val address: NodeAddress, private val expected: String) : BrowserExchange {
    var completions = 0
    var cancelled = false
    var resultOrigin = address
    override fun begin(address: NodeAddress) = "${address.origin}/app/handoff?state=active"
    override fun matches(callback: String) = callback == expected
    override fun complete(callback: String): BrowserCredential {
        completions++
        return BrowserCredential(resultOrigin, "fixture.token")
    }
    override fun cancel() { cancelled = true }
}
