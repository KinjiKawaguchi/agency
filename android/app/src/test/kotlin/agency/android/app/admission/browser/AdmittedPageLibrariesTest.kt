package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The libraries of a request's page through the admitted node: the delegate's answer, and no answer that comes after the admission changed. */
class AdmittedPageLibrariesTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")

    private fun install(read: (String) -> ByteArray?) = active.install(LibrariesNode(read), credential)

    @Test fun theBytesAreTheDelegatesAnswerForTheAddressAsked() {
        install { url -> "from $url".toByteArray() }
        assertEquals("from https://unpkg.com/a@1/a.js", String(active.pageLibraryBytes("https://unpkg.com/a@1/a.js")!!))
    }

    @Test fun aLibraryTheNodeDoesNotGiveIsNoBytes() {
        install { null }
        assertNull(active.pageLibraryBytes("https://unpkg.com/a@1/a.js"))
    }

    @Test fun aNodeThatCannotGiveLibrariesIsOneTheAppCannotUse() {
        active.install(FakeNode(), credential)
        assertEquals(Failure.UPDATE_NODE, assertThrows(NodeFailure::class.java) { active.pageLibraryBytes("https://unpkg.com/a@1/a.js") }.reason)
        assertFalse(active.needsSignIn())
    }

    @Test fun aDisconnectDuringTheReadCannotPublishItsBytes() {
        install { lifecycle.forget(address); "late".toByteArray() }
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { active.pageLibraryBytes("https://unpkg.com/a@1/a.js") }.reason)
    }

    @Test fun aDelegateReplacedDuringTheReadCannotPublishItsBytes() {
        active.restore(LibrariesNode {
            active.restore(LibrariesNode { "new".toByteArray() })
            "old".toByteArray()
        })
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { active.pageLibraryBytes("https://unpkg.com/a@1/a.js") }.reason)
        assertFalse(active.needsSignIn())
        assertEquals("new", String(active.pageLibraryBytes("https://unpkg.com/a@1/a.js")!!))
    }

    @Test fun aSignInEndedByTheNodeEndsTheAdmission() {
        install { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertThrows(NodeFailure::class.java) { active.pageLibraryBytes("https://unpkg.com/a@1/a.js") }
        assertTrue(active.needsSignIn())
    }
}

private class LibrariesNode(private val read: (String) -> ByteArray?) : HomeNode by FakeNode(), PageLibrariesHomeNode {
    override fun pageLibraryBytes(url: String): ByteArray? = read(url)
}
