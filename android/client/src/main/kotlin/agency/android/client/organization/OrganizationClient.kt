package agency.android.client.organization

import agency.android.client.inbox.Me
import agency.android.client.node.*
import agency.android.client.text.shownLabel
import java.util.concurrent.atomic.AtomicReference

/** Blocking reads for one admitted session. Recreate when admission changes; never contacts team nodes. */
class OrganizationClient internal constructor(capabilities: Set<String>, viewer: Me, write: WriteChannel? = null,
    private val get: (String) -> NodeResponse) : Organizations {
    override val unitPage = UnitPageReads(
        states = agency.android.client.organization.state.UnitStateClient(capabilities, viewer, get = get),
        tasks = agency.android.client.organization.tasks.UnitTasksClient(capabilities, viewer, get),
        plugins = agency.android.client.organization.plugins.UnitPluginsClient(viewer, get),
        pluginSpecs = agency.android.client.organization.plugins.UnitPluginSpecsClient(viewer, get),
        marks = agency.android.client.organization.plugins.OrgMarksClient(viewer, get),
        pluginWrites = write?.let { agency.android.client.organization.plugins.PluginWriteClient(viewer, it, "ruleActions" in capabilities) },
        progress = agency.android.client.organization.progress.ProjectProgressClient(capabilities, viewer, get),
        budgets = agency.android.client.organization.budget.BudgetClient(capabilities, viewer, get),
        funding = agency.android.client.organization.budget.FundingClient(capabilities, viewer, get),
        outcomes = agency.android.client.organization.outcomes.OutcomesClient(viewer, get),
        outcomeNumbers = write?.let { agency.android.client.organization.outcomes.OutcomeNumbersClient(viewer, it, get) },
        convergence = agency.android.client.organization.convergence.ConvergenceClient(capabilities, viewer, get),
        targets = write?.takeIf { "targetChanges" in capabilities && !viewer.isGuest }?.let { agency.android.client.organization.targets.TargetChangeClient(viewer, get, it) },
        kpiAdds = write?.takeIf { "kpiChanges" in capabilities && !viewer.isGuest }?.let { agency.android.client.organization.kpis.KpiAddClient(viewer, get, it) },
        talkCustody = write?.takeIf { "talkCustodyChanges" in capabilities && !viewer.isGuest }?.let { agency.android.client.organization.custody.TalkCustodyClient(viewer, get, it) })
    /** The owner's read of an org's people, for a node that serves it (the capability `members`). */
    override val members: agency.android.client.organization.members.OrgMembersSource? =
        if ("members" in capabilities) agency.android.client.organization.members.withAgents(agency.android.client.organization.members.OrgMembersClient(viewer, get), ::chart) else null
    /** The owner's read of an org's history, for a node that serves it (the capability `history`). */
    override val history: agency.android.client.organization.history.OrgHistorySource? =
        if ("history" in capabilities) agency.android.client.organization.history.OrgHistoryClient(viewer, get) else null
    /** The owner's read of whether each org has a recovery key: the node's answer about the viewer, read when it is asked for. */
    override val recoveryKeys: agency.android.client.organization.recovery.RecoveryKeysSource =
        agency.android.client.organization.recovery.RecoveryKeysClient(viewer, get)
    override val account = viewer.account.id
    override val isGuest = viewer.isGuest
    override val organizations = viewer.orgs.map { OrganizationRef(pathId(it.id), shownLabel(it.label), it.isRoot) }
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
