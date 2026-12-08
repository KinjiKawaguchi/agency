package agency.android.client.organization

import agency.android.client.inbox.Me
import agency.android.client.node.*
import agency.android.client.text.shownLabel
import java.util.concurrent.atomic.AtomicReference

/** Blocking reads for one admitted session. Recreate when admission changes; never contacts team nodes. */
class OrganizationClient internal constructor(capabilities: Set<String>, viewer: Me,
    private val get: (String) -> NodeResponse) : Organizations {
    override val unitTasks: agency.android.client.organization.tasks.UnitTasks = agency.android.client.organization.tasks.UnitTasksClient(capabilities, viewer, get)
    override val projectProgress: agency.android.client.organization.progress.ProjectProgressReads =
        agency.android.client.organization.progress.ProjectProgressClient(capabilities, viewer, get)
    override val budgets: agency.android.client.organization.budget.BudgetReads =
        agency.android.client.organization.budget.BudgetClient(capabilities, viewer, get)
    override val funding: agency.android.client.organization.budget.FundingReads =
        agency.android.client.organization.budget.FundingClient(capabilities, viewer, get)
    override val outcomes: agency.android.client.organization.outcomes.OutcomesReads =
        agency.android.client.organization.outcomes.OutcomesClient(viewer, get)
    override val unitStates: agency.android.client.organization.state.UnitStates = agency.android.client.organization.state.UnitStateClient(capabilities, viewer, get)
    override val account = viewer.account.id
    override val isGuest = viewer.isGuest
    override val organizations = viewer.orgs.map { OrganizationRef(pathId(it.id), shownLabel(it.label)) }
    private val allowed = !viewer.isGuest
    private val supported = "orgChart" in capabilities
    private val refused = AtomicReference(emptySet<String>())

    init { requireNode(organizations.map { it.id }.distinct().size == organizations.size) }

    override fun chart(org: String): ChartRead = try {
        val id = pathId(org)
        when {
            !allowed || organizations.none { it.id == id } || id in refused.get() -> ChartRead.Denied
            !supported -> ChartRead.Unsupported
            else -> read(id)
        }
    } catch (failure: NodeFailure) { ChartRead.Failed(failure.reason) }

    private fun read(org: String): ChartRead {
        val response = get("/api/orgs/$org/chart")
        return when (response.status) {
            403, 404 -> { refused.updateAndGet { it + org }; ChartRead.Denied }
            in 300..399, 401 -> ChartRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> {
                val chart = readChart(response.body)
                requireNode(chart.org == org)
                if (chart.shape == 2L) ChartRead.Ready(chart) else ChartRead.Unsupported
            }
            else -> ChartRead.Failed(Failure.REJECTED)
        }
    }
}
