package agency.android.app.admission.browser

import kotlinx.coroutines.flow.*

import agency.android.app.admission.HomeNode
import agency.android.app.admission.ConversationHomeNode
import agency.android.client.talk.*
import agency.android.app.admission.OrganizationHomeNode
import agency.android.app.admission.DecisionLogHomeNode
import agency.android.app.admission.DestinationsHomeNode
import agency.android.client.pairing.DecisionLog
import agency.android.app.admission.DeviceChangesHomeNode
import agency.android.client.metrics.MetricsRead
import agency.android.client.pairing.DeviceChangeResult
import agency.android.app.admission.NodeFactsHomeNode
import agency.android.app.admission.MetricsHomeNode
import agency.android.app.admission.PageLibrariesHomeNode
import agency.android.app.admission.PluginsHomeNode
import agency.android.client.organization.plugins.PluginSwitch
import agency.android.client.organization.plugins.PluginListRead
import agency.android.client.notices.DestinationList
import agency.android.client.organization.Organizations
import agency.android.app.admission.credentials.*
import agency.android.app.enrollment.AccountChanged
import agency.android.app.admission.HeldApprovalsHomeNode
import agency.android.app.admission.SeatClaimsHomeNode
import agency.android.client.organization.claims.*
import agency.android.client.held.HeldApprovalResult
import agency.android.client.held.HeldTermsResult
import agency.android.client.node.*
import agency.android.client.pairing.PairingIdentity

/** Stable identity for the decision outbox across renewed admission to the same home/account. */
internal class AdmittedHomeNode(
    val lease: CredentialLease, private val lifecycle: CredentialLifecycle,
    private var account: String?,
) : HomeNode, ConversationHomeNode, OrganizationHomeNode, NodeFactsHomeNode, PageLibrariesHomeNode, PluginsHomeNode, DestinationsHomeNode, MetricsHomeNode, DeviceChangesHomeNode, DecisionLogHomeNode, HeldApprovalsHomeNode, SeatClaimsHomeNode {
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

    /** The version is the delegate's alone: an answer that comes after the admission changed is not an answer. */
    override fun nodeVersion(): String = call { node ->
        organizationCall(node) { (node as? NodeFactsHomeNode)?.nodeVersion() ?: throw NodeFailure(Failure.UPDATE_NODE) }
    }

    /** The libraries of a page are the delegate's alone: a library that comes after the admission changed is not one. */
    override fun pageLibraryBytes(url: String): ByteArray? = call { node ->
        organizationCall(node) { ((node as? PageLibrariesHomeNode) ?: throw NodeFailure(Failure.UPDATE_NODE)).pageLibraryBytes(url) }
    }

    /** The plugins the node can run are the delegate's alone: an answer that comes after the admission changed is not an answer. */
    override fun plugins(): PluginListRead = call { node ->
        organizationCall(node) { (node as? PluginsHomeNode)?.plugins() ?: throw NodeFailure(Failure.UPDATE_NODE) }
    }

    /**
     * A switch belongs to the admission it was started under, and one whose admission changed while it was out is not a failure and not done: it may have taken effect. Before it is sent the
     * admission is checked (a failure then is a failure: nothing was sent); after it, a replaced delegate or a disconnect makes it [PluginSwitch.NotKnown]. A switch the node did not take
     * because the sign-in ended ends the admission. A switch is never sent again by this wrapper.
     */
    override fun switchPlugin(plugin: String, on: Boolean): PluginSwitch = admittedWrite(
        send = { node -> (node as? PluginsHomeNode ?: throw NodeFailure(Failure.UPDATE_NODE)).switchPlugin(plugin, on) },
        isSignInEnd = { it is PluginSwitch.Failed && it.reason == Failure.NOT_ADMITTED }, failed = PluginSwitch::Failed, notKnown = PluginSwitch.NotKnown,
    )

    /** The claim calls belong to the admission they are made under: a list that comes after it changed is no list, and a write is sent like a switch. */
    override val seatClaims: SeatClaims = object : SeatClaims {
        override fun waiting(): ClaimsRead = try {
            call { node -> organizationCall(node) { claimsOf(node).waiting() } }
        } catch (failure: NodeFailure) { ClaimsRead.Failed(failure.reason) }

        override fun makeLink(org: String, seat: String, email: String) = claimWrite { it.makeLink(org, seat, email) }

        override fun confirm(claim: String, pairingCode: String) = claimWrite { it.confirm(claim, pairingCode) }

        override fun reject(claim: String) = claimWrite { it.reject(claim) }
    }

    private fun claimsOf(node: HomeNode): SeatClaims = (node as? SeatClaimsHomeNode ?: throw NodeFailure(Failure.UPDATE_NODE)).seatClaims

    private fun <T> claimWrite(send: (SeatClaims) -> ClaimWrite<T>): ClaimWrite<T> = admittedWrite(
        send = { node -> send(claimsOf(node)) },
        isSignInEnd = { it is ClaimWrite.Failed && it.reason == Failure.NOT_ADMITTED }, failed = { ClaimWrite.Failed(it) }, notKnown = ClaimWrite.NotKnown,
    )

    /** A signed device change is the same: the admission it was sent under, nothing sent twice, one that may have gone out is not known, a sign-in end ends the admission. */
    override fun sendDeviceChange(signedChange: String): DeviceChangeResult = admittedWrite(
        send = { node -> (node as? DeviceChangesHomeNode ?: throw NodeFailure(Failure.UPDATE_NODE)).sendDeviceChange(signedChange) },
        isSignInEnd = { it is DeviceChangeResult.Failed && it.reason == Failure.NOT_ADMITTED }, failed = DeviceChangeResult::Failed, notKnown = DeviceChangeResult.NotKnown,
    )

    /** The terms are the delegate's alone: an answer that comes after the admission changed is not an answer. */
    override fun heldApprovalTerms(org: String, handle: String): HeldTermsResult = try {
        call { node ->
            organizationCall(node) { (node as? HeldApprovalsHomeNode ?: throw NodeFailure(Failure.UPDATE_NODE)).heldApprovalTerms(org, handle) }
        }
    } catch (failure: NodeFailure) { HeldTermsResult.Failed(failure.reason) }

    /** An approval is sent like a device change: under the admission it was started under, once, one that may have gone out is not known, and a sign-in end ends the admission. */
    override fun sendHeldApproval(org: String, handle: String, signedApproval: String): HeldApprovalResult = admittedWrite(
        send = { node -> (node as? HeldApprovalsHomeNode ?: throw NodeFailure(Failure.UPDATE_NODE)).sendHeldApproval(org, handle, signedApproval) },
        isSignInEnd = { it is HeldApprovalResult.Failed && it.reason == Failure.NOT_ADMITTED }, failed = HeldApprovalResult::Failed, notKnown = HeldApprovalResult.NotKnown,
    )

    private fun <R : Any> admittedWrite(send: (HomeNode) -> R, isSignInEnd: (R) -> Boolean, failed: (Failure) -> R, notKnown: R): R {
        var sent: R? = null
        return try {
            call { node ->
                send(node).also {
                    sent = it
                    if (isSignInEnd(it)) throw NodeFailure(Failure.NOT_ADMITTED)
                    requireDelegate(node)
                }
            }
        } catch (failure: NodeFailure) {
            val done = sent
            when {
                done == null -> failed(failure.reason)
                isSignInEnd(done) -> done
                else -> notKnown
            }
        }
    }

    /** The places notices go to are the delegate's alone: an answer that comes after the admission changed is not an answer. */
    override fun destinations(): DestinationList = call { node ->
        organizationCall(node) { (node as? DestinationsHomeNode)?.destinations() ?: throw NodeFailure(Failure.UPDATE_NODE) }
    }

    /** The node's measurements of itself are the delegate's alone: an answer that comes after the admission changed is not an answer. */
    override fun metrics(days: Int): MetricsRead = call { node ->
        organizationCall(node) { (node as? MetricsHomeNode)?.metrics(days) ?: throw NodeFailure(Failure.UPDATE_NODE) }
    }

    /** The decisions the node holds are the delegate's alone: an answer that comes after the admission changed is not an answer. */
    override fun decisionLog(): DecisionLog = call { node ->
        organizationCall(node) { (node as? DecisionLogHomeNode)?.decisionLog() ?: throw NodeFailure(Failure.UPDATE_NODE) }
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
