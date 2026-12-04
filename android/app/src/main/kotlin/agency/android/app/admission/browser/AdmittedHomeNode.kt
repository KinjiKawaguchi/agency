package agency.android.app.admission.browser

import agency.android.app.admission.HomeNode
import agency.android.app.admission.ConversationHomeNode
import agency.android.client.talk.*
import agency.android.app.admission.credentials.*
import agency.android.app.enrollment.AccountChanged
import agency.android.client.node.*
import agency.android.client.pairing.PairingIdentity

/** Stable identity for the decision outbox across renewed admission to the same home/account. */
internal class AdmittedHomeNode(
    val lease: CredentialLease, private val lifecycle: CredentialLifecycle,
    private var account: String?,
) : HomeNode, ConversationHomeNode {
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

    override fun conversations(): Conversations {
        val initial = talkCall { it }
        return object : Conversations {
            override val account = initial.account
            override val isGuest = initial.isGuest
            override val available = initial.available
            override val canSearch = initial.canSearch
            override val canMarkRead = initial.canMarkRead
            override fun list() = talkCall { it.list() }
            override fun search(query: String) = talkCall { it.search(query) }
            override fun conversation(key: ConversationKey) = talkCall { it.conversation(key) }
            override fun markRead(key: ConversationKey, through: String) = talkCall { it.markRead(key, through) }
            override fun send(submission: SignedMessageSubmission) = talkCall { it.send(submission) }
        }
    }

    private fun <T> talkCall(block: (Conversations) -> T): T = call { node ->
        try {
            val api = (node as? ConversationHomeNode)?.conversations() ?: throw NodeFailure(Failure.UPDATE_NODE)
            if (api.isGuest || api.account != account) {
                expire(node)
                throw AccountChanged()
            }
            requireDelegate(node)
            block(api).also { result ->
                requireDelegate(node)
                if (result == MessageSendResult.SignInRequired) expire(node)
            }
        } catch (failure: ConversationHttpFailure) {
            if (failure.status in 300..399 || failure.status == 401) expire(node)
            throw failure
        }
    }

    private fun requireDelegate(node: HomeNode) = synchronized(lock) {
        if (!lifecycle.isCurrent(lease) || delegate !== node) throw NodeFailure(Failure.NOT_ADMITTED)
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
