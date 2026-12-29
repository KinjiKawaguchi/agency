package agency.android.app.notices

import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.admission.credentials.KeptCredential
import agency.android.client.node.NodeAddress

/**
 * The sign-in as the always-connected mode reads it (agency#5262). The kept one opens only while the phone is unlocked, so what it last opened as is held, in memory only,
 * and given while the phone is locked. It is forgotten when the kept one is gone, when it cannot be opened on an unlocked phone, and when the node refuses it, and ended for
 * good with the mode. A new process holds none, so that after a restart nothing is read until the first unlock.
 */
internal class HeldSignIn(private val kept: CredentialStore, private val isLocked: () -> Boolean) : CredentialStore by kept {
    private var held: KeptCredential? = null
    private var isEnded = false

    @Synchronized
    override fun read(address: NodeAddress): KeptCredential? {
        val opened = try {
            kept.read(address)
        } catch (failure: CredentialUnavailable) {
            if (!isLocked()) {
                forget()
                throw failure
            }
            return held?.takeIf { it.address.origin == address.origin } ?: throw failure
        }
        held = opened.takeUnless { isEnded }
        return opened
    }

    @Synchronized
    fun forget() {
        held = null
    }

    @Synchronized
    fun end() {
        isEnded = true
        forget()
    }
}
