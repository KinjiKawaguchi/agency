package agency.android.app.desk

import agency.android.app.admission.*
import agency.android.app.enrollment.*
import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.inbox.*
import agency.android.inbox.item.*
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

/** Retained across rotations. Disconnect cancels work and discards every account's view state. */
internal class HostModel(
    private val admission: Admission, private val enrollment: Enrollment,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val current = MutableStateFlow(HostState())
    val state: StateFlow<HostState> = current.asStateFlow()
    private var session: Session? = null
    private var operation: Job? = null

    fun connect(input: String) {
        disconnect()
        current.value = HostState(busy = true)
        operation = viewModelScope.launch {
            try {
                val address = NodeAddress.parse(input)
                val (node, snapshot) = withContext(io) {
                    val node = admission.open(address)
                    node to node.inbox()
                }
                session = Session(node, KeyScope(address.origin, snapshot.me.account.id))
                current.value = HostState(address.origin, read = InboxRead.Ready(snapshot), org = snapshot.me.orgs.firstOrNull()?.id)
                readEnrollment()
            } catch (error: CancellationException) { throw error }
            catch (error: Exception) { current.value = HostState(problem = hostProblem(error)) }
        }
    }

    fun disconnect() {
        operation?.cancel()
        operation = null
        session = null
        current.value = HostState()
    }

    fun refresh() {
        val active = session ?: return
        if (current.value.busy) return
        current.update { it.copy(busy = true, read = InboxRead.Loading, enrollment = EnrollmentRead.Checking) }
        operation = viewModelScope.launch {
            try {
                val snapshot = withContext(io) { active.node.inbox() }
                if (snapshot.me.account.id != active.scope.account) throw AccountChanged()
                val org = current.value.org?.takeIf { id -> snapshot.me.orgs.any { it.id == id } }
                    ?: snapshot.me.orgs.firstOrNull()?.id
                current.update { it.copy(busy = false, read = InboxRead.Ready(snapshot), org = org) }
                readEnrollment()
            } catch (error: CancellationException) { throw error }
            catch (_: AccountChanged) { disconnect(); current.value = HostState(problem = HostProblem.ACCOUNT_CHANGED) }
            catch (error: Exception) {
                val failure = error as? NodeFailure ?: NodeFailure(Failure.TRANSPORT)
                current.update { it.copy(busy = false, read = InboxRead.Failed(failure), enrollment = EnrollmentRead.Unavailable) }
            }
        }
    }

    fun selectOrg(org: String) {
        val snapshot = (current.value.read as? InboxRead.Ready)?.snapshot ?: return
        if (current.value.busy || snapshot.me.orgs.none { it.id == org }) return
        current.update { it.copy(org = org) }
        operation = viewModelScope.launch { readEnrollment() }
    }

    fun requestDevice(label: String) {
        val active = session ?: return
        val org = current.value.org ?: return
        if (current.value.busy) return
        current.update { it.copy(busy = true, enrollment = EnrollmentRead.Checking) }
        operation = viewModelScope.launch {
            try {
                val status = withContext(io) { enrollment.request(active.node, active.scope, org, label) }
                current.update { it.copy(busy = false, enrollment = EnrollmentRead.Known(status)) }
            } catch (error: CancellationException) { throw error }
            catch (_: AccountChanged) { disconnect(); current.value = HostState(problem = HostProblem.ACCOUNT_CHANGED) }
            catch (error: Exception) {
                current.update { it.copy(busy = false, enrollment = EnrollmentRead.Failed(hostProblem(error))) }
            }
        }
    }

    private suspend fun readEnrollment() {
        val active = session ?: return
        val snapshot = (current.value.read as? InboxRead.Ready)?.snapshot ?: return
        val org = current.value.org
        if (snapshot.me.isGuest || org == null) {
            current.update { it.copy(busy = false, enrollment = EnrollmentRead.Unavailable) }
            return
        }
        current.update { it.copy(busy = true, enrollment = EnrollmentRead.Checking) }
        val read = try {
            EnrollmentRead.Known(withContext(io) { enrollment.read(active.node, active.scope, org) })
        } catch (error: CancellationException) { throw error }
        catch (error: Exception) { EnrollmentRead.Failed(hostProblem(error)) }
        current.update { it.copy(busy = false, enrollment = read) }
    }

    fun listChanged(list: InboxListState) { current.update { it.copy(list = list) } }
    fun open(entry: InboxEntry) {
        current.update { it.copy(selected = entry.key, list = it.list.open(entry)) }
    }
    fun back() { current.update { it.copy(selected = null, list = it.list.copy(selected = null)) } }
    fun draftChanged(draft: ItemDraft) { current.update { it.copy(drafts = it.drafts + (draft.key to draft)) } }
    fun filterTeam(key: RequestKey) {
        current.update { it.copy(selected = null, list = it.list.copy(selected = null,
            conditions = it.list.conditions.copy(places = setOf("${key.org}/${key.team}")))) }
    }

    private data class Session(val node: HomeNode, val scope: KeyScope)
}
