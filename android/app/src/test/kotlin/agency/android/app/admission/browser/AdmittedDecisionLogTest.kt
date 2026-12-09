package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.pairing.DecisionLog
import agency.android.client.pairing.LoggedDecision
import org.junit.Assert.*
import org.junit.Test

/** The node's decision log is the admitted delegate's alone, and an answer that comes after the admission changed is not an answer. The delegate is a fake. */
class AdmittedDecisionLogTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")
    private fun log(signer: String) = DecisionLog(listOf(LoggedDecision("acme", signer, true)), false)

    private fun install(read: () -> DecisionLog = { log("d-phone") }) = active.install(LogNode(read), credential)
    private fun rejected(block: () -> Any?) = assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { block() }.reason)

    @Test fun theLogIsTheDelegatesAnswer() {
        install { log("d-phone") }
        assertEquals(log("d-phone"), active.decisionLog())
        install { log("d-laptop") }
        assertEquals(log("d-laptop"), active.decisionLog())
    }

    @Test fun aNodeThatCannotGiveItIsOneTheAppCannotUseForThis() {
        active.install(FakeNode(), credential)
        assertEquals(Failure.UPDATE_NODE, assertThrows(NodeFailure::class.java) { active.decisionLog() }.reason)
        assertFalse(active.needsSignIn())
    }

    @Test fun aDisconnectedLeaseIsNotAskedForTheLog() {
        var asked = 0
        install { asked++; log("d-phone") }
        lifecycle.forget(address)
        rejected { active.decisionLog() }
        assertEquals(0, asked)
    }

    @Test fun aDelegateReplacedDuringTheReadCannotPublishTheLog() {
        active.restore(LogNode { active.restore(LogNode { log("d-other") }); log("d-phone") })
        rejected { active.decisionLog() }
        assertFalse(active.needsSignIn())
        assertEquals(log("d-other"), active.decisionLog())
    }

    @Test fun aSignInEndedByTheNodeEndsTheAdmission() {
        install { throw NodeFailure(Failure.NOT_ADMITTED) }
        rejected { active.decisionLog() }
        assertTrue(active.needsSignIn())
    }

    @Test fun aFailureThatIsNotASignInEndKeepsTheAdmission() {
        install { throw NodeFailure(Failure.INVALID_RESPONSE) }
        assertEquals(Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { active.decisionLog() }.reason)
        assertFalse(active.needsSignIn())
    }
}

private class LogNode(private val read: () -> DecisionLog) : HomeNode by FakeNode(), DecisionLogHomeNode {
    override fun decisionLog(): DecisionLog = read()
}
