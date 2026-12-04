package agency.android.app.admission.browser

import agency.android.app.admission.HomeNode
import agency.android.app.admission.OrganizationHomeNode
import agency.android.client.organization.Organizations
import agency.android.app.admission.credentials.*
import agency.android.app.enrollment.AccountChanged
import agency.android.client.node.*
import agency.android.client.pairing.PairingIdentity

/** Stable identity for the decision outbox across renewed admission to the same home/account. */
internal class AdmittedHomeNode(
    val lease: CredentialLease, private val lifecycle: CredentialLifecycle,
    private var account: String?,
) : HomeNode, OrganizationHomeNode {
    override fun organizations(): Organizations = throw NodeFailure(Failure.UPDATE_NODE)

    private val lock = Any()
    private var delegate: HomeNode? = null

    fun install(node: HomeNode, credential: KeptCredential) = synchronized(lock) {
        if (account != null && account != credential.account) throw AccountChanged()
        lifecycle.keep(lease, credential)
        account = credential.account
        delegate = node
    }

    fun restore(node: HomeNode) = synchronized(lock) { delegate = node }
    fun needsSignIn(): Boolean = synchronized(lock) { delegate == null }

    override fun inbox() = call { node ->
        node.inbox().also { snapshot ->
            if (snapshot.me.isGuest || snapshot.me.account.id != account) {
                expire(node)
                throw AccountChanged()
            }
        }
    }
    override fun decisionTime() = call(HomeNode::decisionTime)
    override fun devices() = call(HomeNode::devices)
    override fun requestDevice(label: String, identity: PairingIdentity) = call { it.requestDevice(label, identity) }
    override fun sendDecision(submission: SignedDecisionSubmission) = call { node ->
        node.sendDecision(submission).also { reply ->
            if (reply.status in 300..399 || (reply.status == 401 && reply.reason == "SIGN_IN_AGAIN")) expire(node)
        }
    }

    private fun <T> call(block: (HomeNode) -> T): T {
        val node = synchronized(lock) {
            if (!lifecycle.isCurrent(lease)) throw NodeFailure(Failure.NOT_ADMITTED)
            delegate ?: throw NodeFailure(Failure.NOT_ADMITTED)
        }
        return try {
            block(node).also {
                if (!lifecycle.isCurrent(lease)) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        } catch (failure: NodeFailure) {
            if (failure.reason == Failure.NOT_ADMITTED) expire(node)
            throw failure
        }
    }

    private fun expire(node: HomeNode) = synchronized(lock) {
        if (delegate === node && lifecycle.isCurrent(lease)) {
            delegate = null
            lifecycle.expired(lease)
        }
    }
}
