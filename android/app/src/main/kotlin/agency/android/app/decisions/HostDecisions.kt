package agency.android.app.decisions

import agency.android.app.admission.DecisionLogHomeNode
import agency.android.app.admission.DeviceChangesHomeNode
import agency.android.app.admission.HeldApprovalsHomeNode
import agency.android.app.admission.HomeNode
import agency.android.app.held.*
import agency.android.client.held.HeldApprovalResult
import agency.android.client.held.HeldTermsResult
import agency.android.app.devices.*
import agency.android.app.enrollment.*
import agency.android.app.signing.*
import agency.android.client.inbox.InboxSnapshot
import agency.android.client.node.*
import agency.android.client.pairing.*
import agency.android.inbox.decision.*
import agency.android.inbox.item.*
import androidx.compose.runtime.*
import java.time.Clock
import kotlinx.coroutines.*

/** Supplies platform capabilities without retaining an Activity in the host's ViewModel. */
internal class HostDecisionFactory(
    private val store: DecisionStore, private val deviceKeys: DeviceKeys, private val signingKeys: DecisionKeys,
    private val authentication: DecisionAuthentication,
    private val confirmBefore: () -> Boolean, private val saveConfirmation: (Boolean) -> Unit,
    private val clock: Clock = Clock.systemUTC(), private val io: CoroutineDispatcher = Dispatchers.IO,
    /** The prompt of the system for a removal of a device; none where the platform has none (the list then offers no removal). */
    private val removalAuthentication: DeviceRemovalAuthentication? = null,
    /** The prompt of the system for an approval of a held change; none where the platform has none (the held change then offers no approval). */
    private val heldApprovalAuthentication: HeldApprovalAuthentication? = null,
) {
    suspend fun inspectDisconnect(scope: KeyScope): Set<String>? = inspectKeptDecisions(store, scope, clock, io)

    suspend fun forgetHome(origin: String) = withContext(io) { store.removeHome(origin) }

    suspend fun forget(scope: KeyScope) = withContext(io) { store.remove(scope) }

    fun open(node: HomeNode, scope: KeyScope, jobs: CoroutineScope, current: () -> Boolean,
        onProblem: (Exception) -> Unit): HostDecisions = HostDecisions(node, scope, jobs, store, deviceKeys,
            signingKeys, authentication, confirmBefore(), saveConfirmation, current, onProblem, clock, io, removalAuthentication, heldApprovalAuthentication)
}

/** One admitted connection owns its jobs and its UI session; persisted bytes belong to the home/account. */
internal class HostDecisions(
    private val node: HomeNode, private val scope: KeyScope, private val jobs: CoroutineScope, store: DecisionStore,
    private val deviceKeys: DeviceKeys, private val signingKeys: DecisionKeys,
    private val authentication: DecisionAuthentication, confirmBefore: Boolean, saveConfirmation: (Boolean) -> Unit,
    private val current: () -> Boolean, private val onProblem: (Exception) -> Unit,
    private val clock: Clock = Clock.systemUTC(), private val io: CoroutineDispatcher = Dispatchers.IO,
    removalAuthentication: DeviceRemovalAuthentication? = null,
    heldApprovalAuthentication: HeldApprovalAuthentication? = null,
) {
    private val initial = DecisionFlow(DecisionScope(scope.origin, scope.account), confirmBefore = confirmBefore)
    private var contexts: Map<String, SigningContext> = emptyMap()
    private var signedIn: Set<String> = emptySet()
    var readyOrgs: Set<String> by mutableStateOf(emptySet())
        private set
    private val outbox = DecisionOutbox(scope, initial.session, store, current, ::authorized, ::sign,
        { checked -> withContext(io) { node.sendDecision(checked.submission) } }, clock, io)
    /** The removal of a device from the settings, with this connection's keys, node and prompt; none without a prompt of the system. */
    internal val removal: DeviceRemovalController? = removalAuthentication?.let { authentication ->
        DeviceRemovalController(
            jobs = jobs, io = io,
            ownPublicKey = { deviceKeys.existing(scope)?.publicKey },
            devices = node::devices,
            log = { (node as? DecisionLogHomeNode)?.decisionLog() ?: throw NodeFailure(Failure.UPDATE_NODE) },
            now = clock::instant,
            send = { document -> (node as? DeviceChangesHomeNode)?.sendDeviceChange(document) ?: DeviceChangeResult.Failed(Failure.UPDATE_NODE) },
            pairingCodeOf = { publicKey -> pairingCodeOfKey(publicKey) },
            sign = { toSign -> DeviceRemovalSigner(signingKeys, authentication) { toSign.context.takeIf { current() } }.sign(toSign) },
            contextOf = { removalOf(it) },
            isCurrent = current,
        )
    }

    /** The approval of a held change from the held change's screen, with this connection's keys, node and prompt; none without a prompt of the system. */
    internal val heldApproval: HeldApprovalController? = heldApprovalAuthentication?.let { authentication ->
        HeldApprovalController(
            jobs = jobs, io = io,
            terms = { change -> (node as? HeldApprovalsHomeNode)?.heldApprovalTerms(change.org, change.handle) ?: HeldTermsResult.Failed(Failure.UPDATE_NODE) },
            send = { change, document -> (node as? HeldApprovalsHomeNode)?.sendHeldApproval(change.org, change.handle, document) ?: HeldApprovalResult.Failed(Failure.UPDATE_NODE) },
            nodeTime = node::decisionTime,
            sign = { toSign -> HeldApprovalSigner(signingKeys, authentication) { toSign.context.takeIf { current() } }.sign(toSign) },
            contextOf = { org -> contexts[org] },
            orgName = { org -> org },
            isCurrent = current,
        )
    }

    private fun removalOf(removal: OrgRemoval): SigningContext {
        val publicKey = checkNotNull(deviceKeys.existing(scope)) { "no key" }.publicKey
        return SigningContext(scope, initial.session, removal.org, checkNotNull(removal.signerId), publicKey)
    }

    val session = DecisionSession(initial, jobs, ::submit, saveConfirmation, clock,
        onDiscard = { command -> outbox.discard(command) },
        canSendNow = { command -> current() && command.response.key.org in readyOrgs })

    suspend fun inspectDisconnect(complete: (Set<String>?) -> Unit) = outbox.inspectDisconnect { kept ->
        val unfinished = session.state.recent.filter { it.result == null }.map { it.command.id }
        complete(kept?.plus(unfinished))
    }

    suspend fun restore() {
        val saved = outbox.restore()
        requireCurrent()
        session.change(session.state.copy(recent = saved))
    }

    /** The caller supplies a newly admitted read, never a cached screen, before resuming sign-in holds. */
    suspend fun refresh(snapshot: InboxSnapshot) {
        requireCurrent()
        if (snapshot.me.account.id != scope.account || snapshot.me.isGuest) throw AccountChanged()
        contexts = readContexts(snapshot)
        val removed = outbox.removeUnpaired(contexts)
        requireCurrent()
        session.change(session.state.copy(recent = session.state.recent.filterNot { it.command.id in removed }))
        readyOrgs = contexts.keys.toSet()
        session.wake()
        val waiting = session.state.recent.filter { it.command.response.key.org in readyOrgs &&
            (it.result as? DecisionResult.Retryable)?.kind == RetryKind.SIGN_IN }
        signedIn = signedIn + waiting.map { it.command.id }
        session.resumeAfterSignIn(initial.scope, true) { it.id in signedIn }
    }

    fun unavailable() { contexts = emptyMap(); readyOrgs = emptySet() }

    private suspend fun submit(attempt: DecisionAttempt): DecisionResult {
        requireCurrent()
        val entry = session.state.recent.single { it.attempt == attempt }
        val resumed = entry.command.id in signedIn
        signedIn = signedIn - entry.command.id
        return try { outbox.submit(entry, resumed) }
        catch (cancelled: CancellationException) { throw cancelled }
        catch (notSent: DecisionNotSent) { throw notSent }
        catch (error: Exception) { unavailable(); onProblem(error); throw error }
    }

    /** All failures here precede retention; a rejected prompt restores the draft, not an unknown-delivery row. */
    private suspend fun sign(entry: RecentDecision): SignedDecisionMaterial = try {
        requireCurrent()
        val snapshot = withContext(io) { node.inbox() }
        val fresh = snapshot.requestItem(entry.response.key)
        if (snapshot.me.account.id != scope.account || snapshot.me.isGuest) throw AccountChanged()
        require(fresh != null && fresh.canAnswer && fresh.sameDecisionBasis(entry.item))
        require(entry.response == fresh.response(entry.draft) || entry.response == fresh.response(entry.draft, true))
        contexts = readContexts(snapshot)
        val context = checkNotNull(contexts[entry.response.key.org])
        val at = withContext(io) { node.decisionTime() }
        requireCurrent()
        val signer = DecisionSigner(signingKeys, authentication) { contexts[context.org].takeIf { current() } }
        val document = signer.sign(DecisionToSign(context, entry.response, entry.command.id.replace("-", ""), at.toString(), entry.item))
        SignedDecisionMaterial(document, context.publicKey)
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (_: DecisionSigningCancelled) { throw DecisionNotSent() }
    catch (error: Exception) { unavailable(); onProblem(error); throw DecisionNotSent() }

    /** Re-read admission and this org's exact signer on every attempt, including a restored one. */
    private suspend fun authorized(checked: CheckedDecision): Boolean {
        requireCurrent()
        val snapshot = withContext(io) { node.inbox() }
        if (snapshot.me.account.id != scope.account || snapshot.me.isGuest) throw AccountChanged()
        val context = readContexts(snapshot)[checked.recent.response.key.org] ?: return false
        requireCurrent()
        return context.deviceId == checked.signer && context.publicKey == checked.kept.publicKey
    }

    private suspend fun readContexts(snapshot: InboxSnapshot): Map<String, SigningContext> = withContext(io) {
        val identity = deviceKeys.existing(scope) ?: return@withContext emptyMap()
        val devices = node.devices()
        snapshot.me.orgs.mapNotNull { org ->
            val status = pairingStatus(devices, org.id, identity) as? PairingStatus.Ready ?: return@mapNotNull null
            org.id to SigningContext(scope, initial.session, org.id, status.deviceId, identity.publicKey)
        }.toMap()
    }

    private suspend fun requireCurrent() {
        currentCoroutineContext().ensureActive()
        if (!current()) throw OutboxUnavailable()
    }
}
