package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

class AdmittedNodeVersionTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")

    private fun install(version: () -> String) = active.install(FactsNode(version), credential)

    @Test fun theVersionIsTheDelegatesAnswer() {
        install { "0.8.0" }
        assertEquals("0.8.0", active.nodeVersion())
    }

    @Test fun aNodeThatCannotSayItsVersionIsOneTheAppCannotUse() {
        active.install(FakeNode(), credential)
        assertEquals(Failure.UPDATE_NODE, assertThrows(NodeFailure::class.java) { active.nodeVersion() }.reason)
        assertFalse(active.needsSignIn())
    }

    @Test fun aDisconnectedLeaseIsNotAsked() {
        var asked = 0
        install { asked++; "0.8.0" }
        lifecycle.forget(address)
        rejected { active.nodeVersion() }
        assertEquals(0, asked)
    }

    @Test fun aDisconnectDuringTheReadCannotPublishItsAnswer() {
        install { lifecycle.forget(address); "0.8.0" }
        rejected { active.nodeVersion() }
    }

    @Test fun aDelegateReplacedDuringTheReadCannotPublishItsAnswer() {
        active.restore(FactsNode {
            active.restore(FactsNode { "0.9.0" })
            "0.8.0"
        })
        rejected { active.nodeVersion() }
        assertFalse(active.needsSignIn())
        assertEquals("0.9.0", active.nodeVersion())
    }

    @Test fun aSignInEndedByTheNodeEndsTheAdmission() {
        install { throw NodeFailure(Failure.NOT_ADMITTED) }
        rejected { active.nodeVersion() }
        assertTrue(active.needsSignIn())
    }

    @Test fun anotherFailureIsPassedOnAndKeepsTheAdmission() {
        install { throw NodeFailure(Failure.INVALID_RESPONSE) }
        assertEquals(Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { active.nodeVersion() }.reason)
        assertFalse(active.needsSignIn())
    }

    private fun rejected(block: () -> Any?) {
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { block() }.reason)
    }
}

private class FactsNode(private val version: () -> String) : HomeNode by FakeNode(), NodeFactsHomeNode {
    override fun nodeVersion(): String = version()
}
