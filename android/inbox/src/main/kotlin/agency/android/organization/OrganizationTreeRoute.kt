package agency.android.organization

import agency.android.client.reading.*

import agency.android.client.node.NodeClient
import agency.android.client.node.NodeFailure
import agency.android.client.organization.*
import androidx.compose.runtime.*
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

internal data class OrganizationTreeSource(val organizations: List<OrganizationRef>,
    val unitStates: agency.android.client.organization.state.UnitStates? = null,
    val unitTasks: agency.android.client.organization.tasks.UnitTasks? = null,
    val projectProgress: agency.android.client.organization.progress.ProjectProgressReads? = null,
    val budgets: agency.android.client.organization.budget.BudgetReads? = null,
    val funding: agency.android.client.organization.budget.FundingReads? = null,
    val outcomes: agency.android.client.organization.outcomes.OutcomesReads? = null, val chart: (String) -> ChartRead)

/** Each admitted client owns its read scope. Cancellation prevents an old account's completion from being drawn. */
@Composable
fun OrganizationTreeRoute(client: NodeClient, onSelect: ((String, String) -> Unit)?) {
    OrganizationTreeRoute(client, client::organizations, onSelect)
}

/** The host changes session when its admission is replaced or disconnected. `reads` is where the blocking reads run. */
@Composable
fun OrganizationTreeRoute(session: Any, load: () -> Organizations, onSelect: ((String, String) -> Unit)?,
    reads: CoroutineContext = Dispatchers.IO, talk: agency.android.organization.state.OrganizationTalk? = null) {
    key(session) {
        OrganizationTreeRouteContent({ load().let { OrganizationTreeSource(it.organizations, it.unitStates, it.unitTasks, it.projectProgress, it.budgets, it.funding, it.outcomes, it::chart) } }, onSelect, reads, talk)
    }
}

@Composable
internal fun OrganizationTreeRouteContent(load: () -> OrganizationTreeSource, onSelect: ((String, String) -> Unit)?,
    reads: CoroutineContext = Dispatchers.IO, talk: agency.android.organization.state.OrganizationTalk? = null) {
    val scope = rememberCoroutineScope()
    var attempt by remember { mutableIntStateOf(0) }
    var source by remember { mutableStateOf<OrganizationTreeSource?>(null) }
    var read by remember { mutableStateOf<OrganizationTreeRead>(Reading.Loading) }
    fun update(org: String, state: OrganizationBranchRead) {
        val ready = read as? Reading.Complete ?: return
        val branches = ready.value.map { branch ->
            if (branch.org.id == org) branch.copy(state = state) else branch
        }
        read = Reading.Complete(branches)
    }
    suspend fun readOne(current: OrganizationTreeSource, org: String) {
        val answer = withContext(reads) { current.chart(org) }
        update(org, Reading.Complete(answer))
    }
    LaunchedEffect(attempt) {
        read = Reading.Loading
        val current = try { withContext(reads) { load() } }
            catch (_: NodeFailure) { read = Reading.Unreadable(listOf(Failure("organization read failed"))); return@LaunchedEffect }
        source = current
        read = Reading.Complete(current.organizations.map { OrganizationBranch(it, Reading.Loading) })
        current.organizations.forEach { org -> launch { readOne(current, org.id) } }
    }
    val retry: (String?) -> Unit = { org ->
        val current = source
        if (current == null) attempt++
        else if (org != null) {
            val branch = (read as? Reading.Complete)?.value?.find { it.org.id == org }
            if ((branch?.state as? Reading.Complete)?.value is ChartRead.Failed) {
                update(org, Reading.Loading)
                scope.launch { readOne(current, org) }
            }
        }
    }
    val states = source?.unitStates
    if (states != null && onSelect == null) agency.android.organization.state.OrganizationBrowser(read, retry, states, reads, talk, source?.unitTasks,
        source?.projectProgress, source?.budgets, source?.funding, source?.outcomes)
    else OrganizationTreeScreen(read, retry, onSelect)
}
