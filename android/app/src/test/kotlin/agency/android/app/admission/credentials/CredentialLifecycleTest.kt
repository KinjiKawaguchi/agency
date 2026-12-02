package agency.android.app.admission.credentials

import agency.android.app.enrollment.AccountChanged
import agency.android.client.node.NodeAddress
import org.junit.Assert.*
import org.junit.Test

class CredentialLifecycleTest {
    private val address = NodeAddress.parse("https://example.test")
    private val token = KeptCredential(address, "alice", "fixture.token")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)

    @Test fun cancelledReplacedAndDisconnectedAttemptsCannotKeepACredential() {
        val cancelled = lifecycle.begin(address)
        lifecycle.cancel(cancelled)
        assertThrows(CredentialUnavailable::class.java) { lifecycle.keep(cancelled, token) }
        val replaced = lifecycle.begin(address)
        val active = lifecycle.begin(address)
        assertThrows(CredentialUnavailable::class.java) { lifecycle.keep(replaced, token) }
        lifecycle.cancel(replaced)
        assertTrue(lifecycle.isCurrent(active))
        lifecycle.keep(active, token)
        lifecycle.forget(address)
        assertNull(store.read(address))
        assertFalse(lifecycle.isCurrent(active))
        assertThrows(CredentialUnavailable::class.java) { lifecycle.keep(active, token) }
    }

    @Test fun aFreshSignInAfterExpiryMustKeepTheSameAccountAndHome() {
        store.write(token)
        val lease = lifecycle.begin(address)
        lifecycle.expired(lease)
        assertNull(lifecycle.saved(lease))
        assertThrows(AccountChanged::class.java) { lifecycle.keep(lease, KeptCredential(address, "bob", "fixture.other")) }
        val other = NodeAddress.parse("https://other.example.test")
        assertThrows(CredentialUnavailable::class.java) { lifecycle.keep(lease, KeptCredential(other, "alice", "fixture.other")) }
        lifecycle.keep(lease, token)
        assertSame(token, lifecycle.saved(lease))
    }

    @Test fun oldRefusalsCannotRemoveANewSignIn() {
        val old = lifecycle.begin(address)
        val active = lifecycle.begin(address)
        lifecycle.keep(active, token)
        assertThrows(CredentialUnavailable::class.java) { lifecycle.expired(old) }
        assertSame(token, store.read(address))
    }

    @Test fun aFailedReplacementInvalidatesThePreviousLease() {
        val old = lifecycle.begin(address)
        store.failRead = true
        assertThrows(CredentialUnavailable::class.java) { lifecycle.begin(address) }
        assertFalse(lifecycle.isCurrent(old))
        assertThrows(CredentialUnavailable::class.java) { lifecycle.keep(old, token) }
    }
}

internal class MemoryCredentials : CredentialStore {
    private var values: Map<String, KeptCredential> = emptyMap()
    var failRead = false
    var failWrite = false
    override fun read(address: NodeAddress): KeptCredential? {
        if (failRead) throw CredentialUnavailable()
        return values[address.origin]
    }
    override fun write(credential: KeptCredential) {
        if (failWrite) throw CredentialUnavailable()
        values = values + (credential.address.origin to credential)
    }
    override fun remove(address: NodeAddress) { values = values - address.origin }
}
