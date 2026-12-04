package agency.android.organization

import agency.android.client.node.NodeClient
import agency.android.client.node.NodeFailure
import agency.android.client.organization.*
import androidx.compose.runtime.*
import kotlinx.coroutines.*

internal data class OrganizationTreeSource(val organizations: List<OrganizationRef>,
    val unitStates: agency.android.client.organization.state.UnitStates? = null,
    val unitTasks: agency.android.client.organization.tasks.UnitTasks? = null,
    val unitBudgets: agency.android.client.organization.budget.UnitBudgetReads? = null,
    val outcomes: agency.android.client.organization.outcomes.OutcomeReads? = null,
    val targetsSupported: Boolean = false, val chart: (String) -> ChartRead)

/** Each admitted client owns its read scope. Cancellation prevents an old account's completion from being drawn. */
@Composable
fun OrganizationTreeRoute(client: NodeClient, onSelect: ((String, String) -> Unit)?) {
    OrganizationTreeRoute(client, client::organizations, onSelect)
}

/** The host changes session when its admission is replaced or disconnected. */
@Composable
fun OrganizationTreeRoute(session: Any, load: () -> Organizations, onSelect: ((String, String) -> Unit)?) {
    key(session) {
        OrganizationTreeRouteContent({ load().let { OrganizationTreeSource(it.organizations, it.unitStates, it.unitTasks, it.unitBudgets, it.outcomes, it.targetsSupported, it::chart) } }, onSelect)
    }
}

@Composable
internal fun OrganizationTreeRouteContent(load: () -> OrganizationTreeSource, onSelect: ((String, String) -> Unit)?) {
    val scope = rememberCoroutineScope()
    var attempt by remember { mutableIntStateOf(0) }
    var source by remember { mutableStateOf<OrganizationTreeSource?>(null) }
    var read by remember { mutableStateOf<OrganizationTreeRead>(OrganizationTreeRead.Loading) }
    fun update(org: String, state: OrganizationBranchRead) {
        val ready = read as? OrganizationTreeRead.Ready ?: return
        read = ready.copy(branches = ready.branches.map { if (it.org.id == org) it.copy(state = state) else it })
    }
    suspend fun readOne(current: OrganizationTreeSource, org: String) {
        val answer = withContext(Dispatchers.IO) { current.chart(org) }
        update(org, OrganizationBranchRead.Answer(answer))
    }
    LaunchedEffect(attempt) {
        read = OrganizationTreeRead.Loading
        val current = try { withContext(Dispatchers.IO) { load() } }
            catch (_: NodeFailure) { read = OrganizationTreeRead.Failed; return@LaunchedEffect }
        source = current
        read = OrganizationTreeRead.Ready(current.organizations.map { OrganizationBranch(it, OrganizationBranchRead.Loading) })
        current.organizations.forEach { org -> launch { readOne(current, org.id) } }
    }
    val retry: (String?) -> Unit = { org ->
        val current = source
        if (current == null) attempt++
        else if (org != null) {
            val branch = (read as? OrganizationTreeRead.Ready)?.branches?.find { it.org.id == org }
            if ((branch?.state as? OrganizationBranchRead.Answer)?.chart is ChartRead.Failed) {
                update(org, OrganizationBranchRead.Loading)
                scope.launch { readOne(current, org) }
            }
        }
    }
    val states = source?.unitStates
    if (states != null && onSelect == null) agency.android.organization.state.OrganizationBrowser(read, retry, states, source?.unitTasks, source?.unitBudgets, source?.outcomes, source?.targetsSupported == true)
    else OrganizationTreeScreen(read, retry, onSelect)
}
