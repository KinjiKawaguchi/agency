package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.notices.Destination
import agency.android.client.notices.DestinationKind
import agency.android.client.notices.DestinationList
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test

/** The places the node sends notices to are the admitted delegate's alone: asked of it, and never published by an admission that changed meanwhile. */
class AdmittedDestinationsTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")
    private fun list(label: String) = DestinationList(listOf(Destination(DestinationKind.BROWSER, "b1", label, Instant.parse("2026-12-01T10:00:00Z"))))

    private fun install(read: () -> DestinationList) = active.install(PlacesNode(read), credential)

    @Test fun theListIsTheDelegatesAnswer() {
        install { list("Chrome") }
        assertEquals(list("Chrome"), active.destinations())
    }

    @Test fun aNodeThatCannotSayWhereItSendsIsOneTheAppCannotUseForThis() {
        active.install(FakeNode(), credential)
        assertEquals(Failure.UPDATE_NODE, assertThrows(NodeFailure::class.java) { active.destinations() }.reason)
        assertFalse(active.needsSignIn())
    }

    @Test fun aDisconnectedLeaseIsNotAsked() {
        var asked = 0
        install { asked++; list("Chrome") }
        lifecycle.forget(address)
        rejected { active.destinations() }
        assertEquals(0, asked)
    }

    @Test fun aDisconnectDuringTheReadCannotPublishItsAnswer() {
        install { lifecycle.forget(address); list("Chrome") }
        rejected { active.destinations() }
    }

    @Test fun aDelegateReplacedDuringTheReadCannotPublishItsAnswer() {
        active.restore(PlacesNode {
            active.restore(PlacesNode { list("Safari") })
            list("Chrome")
        })
        rejected { active.destinations() }
        assertFalse(active.needsSignIn())
        assertEquals(list("Safari"), active.destinations())
    }

    @Test fun aSignInEndedByTheNodeEndsTheAdmission() {
        install { throw NodeFailure(Failure.NOT_ADMITTED) }
        rejected { active.destinations() }
        assertTrue(active.needsSignIn())
    }

    @Test fun anotherFailureIsPassedOnAndKeepsTheAdmission() {
        install { throw NodeFailure(Failure.INVALID_RESPONSE) }
        assertEquals(Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { active.destinations() }.reason)
        assertFalse(active.needsSignIn())
    }

    private fun rejected(block: () -> Any?) {
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { block() }.reason)
    }
}

private class PlacesNode(private val read: () -> DestinationList) : HomeNode by FakeNode(), DestinationsHomeNode {
    override fun destinations(): DestinationList = read()
}
