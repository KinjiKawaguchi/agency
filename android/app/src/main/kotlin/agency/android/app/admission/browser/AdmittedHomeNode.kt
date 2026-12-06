package agency.android.app.admission.browser

import kotlinx.coroutines.flow.*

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
    private val readSession = MutableStateFlow<Any>(Any())
    override val organizationSession: StateFlow<Any> = readSession.asStateFlow()
    private val lock = Any()
    private var delegate: HomeNode? = null
    private var organizationReader: Pair<HomeNode, Organizations>? = null

    fun install(node: HomeNode, credential: KeptCredential) = synchronized(lock) {
        if (account != null && account != credential.account) throw AccountChanged()
        lifecycle.keep(lease, credential)
        account = credential.account
        delegate = node
        readSession.value = Any()
    }

    fun restore(node: HomeNode) = synchronized(lock) {
        delegate = node
        readSession.value = Any()
    }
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

    override fun organizations(): Organizations = call { node ->
        synchronized(lock) { organizationReader?.takeIf { it.first === node }?.second }
            ?.let { requireDelegate(node); return@call it }
        val reader = organizationCall(node) {
            val source = (node as? OrganizationHomeNode)?.organizations()
                ?: throw NodeFailure(Failure.UPDATE_NODE)
            if (source.isGuest || source.account != account) throw NodeFailure(Failure.NOT_ADMITTED)
            AdmittedOrganizations(source, object : OrganizationReadBoundary {
                override fun <T> read(block: () -> T): T = organizationCall(node, block)
            })
        }
        synchronized(lock) {
            requireDelegate(node)
            organizationReader?.takeIf { it.first === node }?.second
                ?: reader.also { organizationReader = node to it }
        }
    }

    private fun requireDelegate(node: HomeNode) = synchronized(lock) {
        if (!lifecycle.isCurrent(lease) || delegate !== node) throw NodeFailure(Failure.NOT_ADMITTED)
    }

    private fun <T> organizationCall(node: HomeNode, block: () -> T): T = try {
        requireDelegate(node)
        block().also { requireDelegate(node) }
    } catch (failure: NodeFailure) {
        if (failure.reason == Failure.NOT_ADMITTED) expire(node)
        throw failure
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
