package agency.android.app.desk

import agency.android.app.admission.*
import agency.android.app.enrollment.*
import agency.android.app.notices.NoticeTarget
import agency.android.app.notices.lists
import agency.android.app.decisions.*
import agency.android.app.talk.host.*
import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.reading.Reading
import agency.android.client.talk.ConversationKey
import agency.android.organization.state.OrganizationTalk
import agency.android.inbox.*
import agency.android.inbox.item.*
import agency.android.inbox.item.explanation.PageLibraryReader
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

/** Retained across rotations. Disconnect cancels work and discards every account's view state. */
internal class HostModel(
    private val admission: Admission, private val enrollment: Enrollment,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val decisions: HostDecisionFactory? = null,
    private val talkStorage: agency.android.app.talk.storage.HostTalkStorage? = null,
    private val messages: HostMessageFactory? = null,
    private val notices: agency.android.app.notices.HostNotices? = null,
) : ViewModel() {
    private val current = MutableStateFlow(HostState())
    val state: StateFlow<HostState> = current.asStateFlow()
    val talk by lazy { HostTalk(viewModelScope, io) {
        disconnect(); current.value = HostState(problem = HostProblem.ACCOUNT_CHANGED)
    } }
    private var session: Session? = null
    private var operation: Job? = null
    /** The read of the inbox under way, if any: what a read the person asks for joins. */
    private var inboxRead: Job? = null
    private var decisionJobs: Job? = null
    private var cleanup: Job? = null
    private var retiredScopes: Set<KeyScope> = emptySet()
    private var pendingAddress: NodeAddress? = null
    private val tappedNotice = MutableStateFlow<NoticeTarget?>(null)
    private var retiredAdmissions: Set<String> = emptySet()
    private var retiredHomeOutboxes: Set<String> = emptySet()
    private var retiredTalkHomes: Set<String> = emptySet()
    private var hasBeenOpened = false
    private var keptConnection: Job? = null
    /** The tap that waits while the kept home is read from the notices' files. */
    private var tapForKeptHome: NoticeTarget? = null

    val departure by lazy {
        DisconnectGuard(viewModelScope, ::inspectDeparture) { next ->
            disconnect()
            if (next != null) connect(next)
        }
    }

    private suspend fun inspectDeparture(complete: (DisconnectSnapshot) -> Unit) {
        val active = session
        val address = pendingAddress
        val origin = active?.scope?.origin ?: address?.origin
        val report: suspend (agency.android.app.talk.storage.TalkHomeSnapshot) -> Unit = { storage ->
            val finish: (Set<String>?) -> Unit = { ids ->
                if (session !== active || pendingAddress != address) throw CancellationException()
                val inspected = current.value.messages?.inspected(storage) ?: storage
                complete(DisconnectSnapshot(ids, inspected.messages?.ids, inspected.drafts?.ids, inspected.revision))
            }
            val host = current.value.decisions
            if (active == null) finish(if (address == null) emptySet() else null)
            else if (host != null) host.inspectDisconnect(finish)
            else finish(decisions?.inspectDisconnect(active.scope) ?: if (decisions == null) emptySet() else null)
        }
        if (origin != null && talkStorage != null) talkStorage.inspect(origin, io, report)
        else report(agency.android.app.talk.storage.TalkHomeSnapshot.empty())
    }

    fun connect(input: String) {
        if (current.value.busy && !current.value.disconnecting) return
        if (session != null || (pendingAddress != null && pendingAddress?.origin != input)) {
            departure.request(input); return
        }
        openConnection(input)
    }

    /** Re-read the same credential without retiring its admission or pending decisions. */
    fun retryCredential() {
        if (current.value.busy || departure.state.value != null) return
        if (session != null) refresh()
        else pendingAddress?.let { openConnection(it.origin) }
    }

    private fun openConnection(input: String, isByItself: Boolean = false) {
        talk.reset()
        val keptAddress = input.takeIf { isByItself }
        current.value = HostState(busy = true, keptAddress = keptAddress, recoveryAddress = current.value.recoveryAddress,
            problem = current.value.problem?.takeIf { it == HostProblem.TALK_DISCARD })
        operation = viewModelScope.launch {
            try {
                cleanup?.join()
                removeRetiredScopes()
                current.update { it.copy(problem = null) }
                val address = NodeAddress.parse(input)
                pendingAddress = address
                val (node, snapshot) = withContext(io) {
                    val node = admission.open(address)
                    node to node.inbox()
                }
                val active = Session(node, KeyScope(address.origin, snapshot.me.account.id), snapshot.me.isGuest)
                session = active
                if (!snapshot.me.isGuest) notices?.signedIn(address.origin)
                current.value = HostState(address.origin, read = inboxReading(snapshot), org = snapshot.me.orgs.firstOrNull()?.id,
                    canTalk = !snapshot.me.isGuest && node is ConversationHomeNode,
                    organizations = (node as? OrganizationHomeNode)?.takeUnless { snapshot.me.isGuest },
                    nodeFacts = (node as? NodeFactsHomeNode)?.takeUnless { snapshot.me.isGuest },
                    pageLibraries = (node as? PageLibrariesHomeNode)?.takeUnless { snapshot.me.isGuest }?.let { PageLibraryReader(it::pageLibraryBytes) },
                    devices = if (snapshot.me.isGuest) null else node::devices,
                    destinations = (node as? DestinationsHomeNode)?.takeUnless { snapshot.me.isGuest }?.let { it::destinations },
                    plugins = (node as? PluginsHomeNode)?.takeUnless { snapshot.me.isGuest },
                    claims = (node as? agency.android.app.admission.SeatClaimsHomeNode)?.takeUnless { snapshot.me.isGuest },
                    metrics = (node as? MetricsHomeNode)?.takeUnless { snapshot.me.isGuest })
                readEnrollment()
                openDecisions(active, snapshot)
                openMessages(active)
            } catch (error: CancellationException) { throw error }
            catch (error: Exception) {
                current.value = HostState(problem = hostProblem(error), keptAddress = keptAddress, recoveryAddress =
                    pendingAddress?.origin?.takeIf { hostProblem(error) == HostProblem.KEPT_SIGN_IN || current.value.recoveryAddress != null })
            }
        }
    }

    /** The notice a person tapped, until the screen has opened what it names or found there is nothing to open. */
    val noticeTarget: kotlinx.coroutines.flow.StateFlow<NoticeTarget?> get() = tappedNotice

    /** The app was opened. The first time, with no home connected or being connected, it connects by itself to the kept home. */
    fun opened() {
        if (hasBeenOpened) return
        hasBeenOpened = true
        if (current.value.address == null && !current.value.busy) connectToKeptHome()
    }

    /**
     * A tap on a notice. With a home connected or being connected the tap waits for the screen. With none, the app connects to the kept home as when it is opened, and the tap
     * waits for that; with no such home, or one whose kept sign-in the node refuses, it is dropped and the person is at the connection screen.
     */
    fun noticeTapped(target: NoticeTarget) {
        val state = current.value
        if (state.address != null || state.busy) {
            // The job may have read the change, or the request, after this screen did, so the list is read again before it is shown. A home being connected is being read already.
            if (target == NoticeTarget.HeldChanges || target is NoticeTarget.Request && !state.read.lists(target)) refresh()
            tappedNotice.value = target
            return
        }
        if (notices == null) return
        tapForKeptHome = target
        connectToKeptHome()
    }

    /** Connects to the home the notices were set up for, with the sign-in already kept for it and nothing else. */
    private fun connectToKeptHome() {
        val kept = notices ?: return
        if (keptConnection?.isActive == true) return
        keptConnection = viewModelScope.launch { connectTo(kept) }
    }

    private suspend fun connectTo(kept: agency.android.app.notices.HostNotices) {
        val origin = withContext(io) { kept.keptHome() }
        val tap = tapForKeptHome
        tapForKeptHome = null
        // The person may have begun to connect while the files were read: what they began is theirs. A kept home the app itself could not reach is tried again.
        val isPersonsOwn = pendingAddress != null && current.value.keptAddress != origin
        if (origin == null || current.value.address != null || current.value.busy || session != null || isPersonsOwn) return
        tappedNotice.value = tap
        openConnection(origin, isByItself = true)
        val ended = current.first { !it.busy }
        if (ended.address != null) return
        tappedNotice.value = null
        // A sign-in that is not usable any more ends the notices of this home; a home that could not be reached does not.
        if (ended.problem in SIGN_IN_ENDED) kept.signedOut()
    }

    fun noticeOpened() { tappedNotice.value = null }

    fun disconnect() {
        notices?.signedOut()
        tappedNotice.value = null
        talk.reset()
        departure.cancel()
        val oldOperation = operation
        val oldDecisions = decisionJobs
        val oldMessages = current.value.messages?.close()
        val oldScope = session?.scope
        val oldAddress = pendingAddress
        val oldTalkHome = oldScope?.origin ?: oldAddress?.origin
        pendingAddress = null
        operation?.cancel()
        operation = null
        decisionJobs?.cancel()
        decisionJobs = null
        session = null
        current.value = HostState()
        if (oldTalkHome != null && talkStorage != null) retiredTalkHomes = retiredTalkHomes + oldTalkHome
        if (oldAddress != null || (oldScope != null && decisions != null) || retiredTalkHomes.isNotEmpty()) {
            if (oldScope != null && decisions != null) retiredScopes = retiredScopes + oldScope
            if (oldAddress != null) {
                retiredAdmissions = retiredAdmissions + oldAddress.origin
                if (oldScope == null && decisions != null) retiredHomeOutboxes = retiredHomeOutboxes + oldAddress.origin
            }
            val previous = cleanup
            current.value = HostState(busy = true, disconnecting = true)
            cleanup = viewModelScope.launch(start = CoroutineStart.UNDISPATCHED) {
                // Finish even if the Activity goes away; no old writer may recreate the removed file.
                withContext(NonCancellable) {
                    previous?.join()
                    oldOperation?.join()
                    oldDecisions?.join()
                    oldMessages?.join()
                    try { removeRetiredScopes() }
                    catch (error: Exception) { current.update { it.copy(problem = hostProblem(error)) } }
                    finally { current.update { if (it.disconnecting) it.copy(busy = false, disconnecting = false) else it } }
                }
            }
        }
    }

    private suspend fun removeRetiredScopes() {
        talkStorage?.retireHomes(retiredTalkHomes, io) { origin ->
            withContext(io) { admission.forget(NodeAddress.parse(origin)) }
            retiredAdmissions = retiredAdmissions - origin
        }
        retiredTalkHomes = emptySet()
        for (origin in retiredAdmissions) {
            withContext(io) { admission.forget(NodeAddress.parse(origin)) }
            retiredAdmissions = retiredAdmissions - origin
        }
        for (origin in retiredHomeOutboxes) {
            decisions?.forgetHome(origin)
            retiredHomeOutboxes = retiredHomeOutboxes - origin
        }
        for (scope in retiredScopes) {
            decisions?.forget(scope)
            retiredScopes = retiredScopes - scope
        }
    }

    /**
     * A read the person asked for, by pulling the list down or by the button of a failed read. A read already under way is
     * the one they get: it is not started again.
     */
    fun readAgain() {
        if (session == null || current.value.isReadAsked || departure.state.value != null) return
        current.update { it.copy(isReadAsked = true) }
        viewModelScope.launch {
            val running = inboxRead?.takeIf { it.isActive } ?: run {
                state.first { !it.busy }
                refresh()
                inboxRead
            }
            running?.join()
            current.update { it.copy(isReadAsked = false) }
        }
    }

    /** The app is in front again: the inbox may have changed meanwhile, and an open request with it. Nothing shows the read. */
    fun readOnReturn() {
        refresh()
        talk.returned()
    }

    fun refresh() {
        val active = session ?: return
        if (current.value.busy || departure.state.value != null) return
        // What was read stays on the screen while it is read again, and after a read that fails.
        val kept = current.value.read.takeIf { it.snapshotSoFar() != null }
        current.update { it.copy(busy = true, problem = null, read = kept ?: Reading.Loading,
            readProblem = it.readProblem.takeIf { kept != null }, enrollment = if (kept == null) Reading.Loading else it.enrollment) }
        operation = viewModelScope.launch {
            try {
                val snapshot = readAdmitted(active)
                if (snapshot.me.account.id != active.scope.account || snapshot.me.isGuest != active.guest) throw AccountChanged()
                val org = current.value.org?.takeIf { id -> snapshot.me.orgs.any { it.id == id } }
                    ?: snapshot.me.orgs.firstOrNull()?.id
                current.update { it.copy(busy = false, read = inboxReading(snapshot), readProblem = null, org = org, recoveryAddress = null) }
                readEnrollment()
                refreshDecisions(snapshot)
                current.value.messages?.refresh()
            } catch (error: CancellationException) { throw error }
            catch (_: AccountChanged) { disconnect(); current.value = HostState(problem = HostProblem.ACCOUNT_CHANGED) }
            catch (error: Exception) {
                current.value.decisions?.unavailable()
                showReadFailure(active, error, kept)
            }
        }
        inboxRead = operation
    }

    /** A list that stays says the failure itself; recovering a kept sign-in is drawn beside it. */
    private fun showReadFailure(active: Session, error: Exception, kept: InboxReading?) {
        val failure = error as? NodeFailure ?: NodeFailure(Failure.TRANSPORT)
        val problem = hostProblem(error)
        val stays = when (kept) {
            null -> inboxFailure(failure)
            is Reading.Complete -> kept.copy(refreshFailed = problem.name)
            else -> kept
        }
        current.update { previous -> previous.copy(busy = false, read = stays, readProblem = problem,
            enrollment = previous.enrollment.takeIf { kept != null },
            problem = problem.takeIf { kept == null || it == HostProblem.KEPT_SIGN_IN },
            recoveryAddress = active.scope.origin.takeIf { problem == HostProblem.KEPT_SIGN_IN || previous.recoveryAddress != null }) }
    }

    private suspend fun readAdmitted(active: Session): InboxSnapshot = withContext(io) {
        try { active.node.inbox() }
        catch (failure: NodeFailure) {
            if (failure.reason != Failure.NOT_ADMITTED) throw failure
            admission.open(NodeAddress.parse(active.scope.origin))
            active.node.inbox()
        }
    }

    /** Opens the talk entry, on [select]'s conversation when one is named. */
    fun openTalk(select: ConversationKey? = null) {
        val active = session ?: return
        if (active.guest || !current.value.canTalk || current.value.busy || departure.state.value != null) return
        val source = active.node as? ConversationHomeNode ?: return
        talk.open(select) {
            val snapshot = readAdmitted(active)
            if (snapshot.me.account.id != active.scope.account || snapshot.me.isGuest) throw AccountChanged()
            source.conversations()
        }
    }

    /** Talking from the organization screens: null when this account is offered no talking. */
    fun organizationTalk(): OrganizationTalk? {
        val active = session ?: return null
        if (active.guest || !current.value.canTalk) return null
        val source = active.node as? ConversationHomeNode ?: return null
        return OrganizationTalk({ source.conversations().list().agents }, { key -> openTalk(key) })
    }

    fun refreshTalk() {
        refresh()
        talk.refresh()
    }

    private fun openMessages(active: Session) {
        val factory = messages ?: return
        val storage = talkStorage ?: return
        if (active.guest || active.node !is ConversationHomeNode) return
        val host = factory.open(active.node, active.scope, viewModelScope, storage,
            { session === active }, { talk.refresh() }, {
                if (session === active) { disconnect(); current.value = HostState(problem = HostProblem.ACCOUNT_CHANGED) }
            })
        current.update { it.copy(messages = host) }
    }

    fun selectOrg(org: String) {
        val snapshot = current.value.read.snapshotSoFar() ?: return
        if (current.value.busy || departure.state.value != null || snapshot.me.orgs.none { it.id == org }) return
        // The answer of the other org is not this one's.
        current.update { it.copy(org = org, enrollment = Reading.Loading) }
        operation = viewModelScope.launch { readEnrollment() }
    }

    fun requestDevice(label: String) {
        val active = session ?: return
        val org = current.value.org ?: return
        if (current.value.busy || departure.state.value != null) return
        current.update { it.copy(busy = true, enrollment = Reading.Loading) }
        operation = viewModelScope.launch {
            try {
                val status = withContext(io) { enrollment.request(active.node, active.scope, org, label) }
                current.update { it.copy(busy = false, enrollment = Reading.Complete(status)) }
            } catch (error: CancellationException) { throw error }
            catch (_: AccountChanged) { disconnect(); current.value = HostState(problem = HostProblem.ACCOUNT_CHANGED) }
            catch (error: Exception) {
                current.update { it.copy(busy = false, enrollment = hostReadFailure(hostProblem(error))) }
            }
        }
    }

    private suspend fun readEnrollment() {
        val active = session ?: return
        val snapshot = current.value.read.snapshotSoFar() ?: return
        val org = current.value.org
        if (snapshot.me.isGuest || org == null) {
            current.update { it.copy(busy = false, enrollment = null) }
            return
        }
        current.update { it.copy(busy = true, enrollment = it.enrollment ?: Reading.Loading) }
        val read = try {
            Reading.Complete(withContext(io) { enrollment.read(active.node, active.scope, org) })
        } catch (error: CancellationException) { throw error }
        catch (error: Exception) { hostReadFailure(hostProblem(error)) }
        current.update { it.copy(busy = false, enrollment = read) }
    }

    fun listChanged(list: InboxListState) { current.update { it.copy(list = list) } }
    fun open(entry: InboxEntry) {
        if (entry.change != null) current.value.decisions?.session?.let {
            it.change(it.state.copy(selected = null, confirmation = null))
        }
        current.update { it.copy(selected = entry.key, list = it.list.open(entry), namedMissing = null) }
        openSelectedRequestToSign()
    }

    /** The inbox with the changes held for the owner's signature and nothing else, and no item open. */
    fun showHeldChanges() {
        current.value.decisions?.session?.let { it.change(it.state.copy(selected = null, confirmation = null)) }
        current.update { it.copy(selected = null, namedMissing = null, askedConditions = InboxConditions(kind = InboxGroup.SIGNATURES)) }
    }
    fun askedConditionsShown() { current.update { it.copy(askedConditions = null) } }
    fun back() { current.update { it.copy(selected = null, list = it.list.copy(selected = null), namedMissing = null) } }

    /** The inbox with no item open, saying that it does not hold the request a notice named. */
    fun showMissing(target: NoticeTarget.Request) {
        current.value.decisions?.session?.let { it.change(it.state.copy(selected = null, confirmation = null)) }
        current.update { it.copy(selected = null, list = it.list.copy(selected = null), namedMissing = target) }
    }
    fun draftChanged(draft: ItemDraft) { current.update { it.copy(drafts = it.drafts + (draft.key to draft)) } }
    fun filterTeam(key: RequestKey) {
        current.update { it.copy(selected = null, list = it.list.copy(selected = null,
            conditions = it.list.conditions.copy(places = setOf("${key.org}/${key.team}")))) }
    }

    private suspend fun openDecisions(active: Session, snapshot: InboxSnapshot) {
        val factory = decisions ?: return
        if (snapshot.me.isGuest) return
        val job = SupervisorJob(viewModelScope.coroutineContext[Job])
        decisionJobs = job
        val host = factory.open(active.node, active.scope, CoroutineScope(viewModelScope.coroutineContext + job),
            { session === active && job.isActive }, { error ->
                if (session === active) {
                    if (error is AccountChanged) { disconnect(); current.value = HostState(problem = HostProblem.ACCOUNT_CHANGED) }
                    else current.update { it.copy(problem = hostProblem(error)) }
                }
            })
        try {
            host.restore()
            current.update { it.copy(decisions = host) }
            openSelectedRequestToSign()
            refreshDecisions(snapshot)
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (error: Exception) { host.unavailable(); current.update { it.copy(problem = hostProblem(error)) } }
    }

    /**
     * The screen that signs keeps its own selection and reads none of the host's: a request the host was asked to open, as by a tap on its notice, is opened in it, at once or
     * when that screen comes. The host then keeps none, so that one step back closes it.
     */
    private fun openSelectedRequestToSign() {
        val state = current.value
        val session = state.decisions?.session ?: return
        val snapshot = state.read.snapshotSoFar() ?: return
        val entry = snapshot.entries().firstOrNull { it.key == state.selected } ?: return
        val item = entry.team?.let { team -> entry.request?.let { snapshot.requestItem(RequestKey(entry.org, team, it.id)) } } ?: return
        session.change(session.state.open(item))
        current.update { it.copy(selected = null) }
    }

    private suspend fun refreshDecisions(snapshot: InboxSnapshot) {
        val host = current.value.decisions ?: return
        try { host.refresh(snapshot) }
        catch (cancelled: CancellationException) { throw cancelled }
        catch (error: Exception) { host.unavailable(); current.update { it.copy(problem = hostProblem(error)) } }
    }

    private data class Session(val node: HomeNode, val scope: KeyScope, val guest: Boolean)
}
