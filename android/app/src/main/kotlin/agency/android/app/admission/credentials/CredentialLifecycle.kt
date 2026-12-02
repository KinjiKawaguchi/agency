package agency.android.app.admission.credentials

import agency.android.app.enrollment.AccountChanged
import agency.android.client.node.NodeAddress

/** The lease identifies one in-memory admission attempt; it is never persisted or restored from an Intent. */
internal class CredentialLease internal constructor(val address: NodeAddress, internal val account: String?) {
    override fun toString() = "CredentialLease(redacted)"
}

/** Serialize keeping a credential against replacement and disconnect so late work cannot recreate it. */
internal class CredentialLifecycle(private val store: CredentialStore) {
    private val lock = Any()
    private var current: CredentialLease? = null

    fun begin(address: NodeAddress): CredentialLease = synchronized(lock) {
        current = null
        CredentialLease(address, store.read(address)?.account).also { current = it }
    }

    fun saved(lease: CredentialLease): KeptCredential? = synchronized(lock) {
        requireCurrent(lease)
        store.read(lease.address)
    }

    fun keep(lease: CredentialLease, credential: KeptCredential) = synchronized(lock) {
        requireCurrent(lease)
        if (credential.address.origin != lease.address.origin) throw CredentialUnavailable()
        if (lease.account != null && lease.account != credential.account) throw AccountChanged()
        store.write(credential)
    }

    /** A sign-in refusal removes the credential while preserving the expected account for a new sign-in. */
    fun expired(lease: CredentialLease) = synchronized(lock) {
        requireCurrent(lease)
        store.remove(lease.address)
    }

    fun cancel(lease: CredentialLease) = synchronized(lock) { if (current === lease) current = null }
    fun isCurrent(lease: CredentialLease): Boolean = synchronized(lock) { current === lease }

    fun forget(address: NodeAddress) = synchronized(lock) {
        if (current?.address?.origin == address.origin) current = null
        store.remove(address)
    }

    private fun requireCurrent(lease: CredentialLease) {
        if (current !== lease) throw CredentialUnavailable()
    }
}
