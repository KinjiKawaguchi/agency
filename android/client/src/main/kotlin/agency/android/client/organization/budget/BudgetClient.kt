package agency.android.client.organization.budget

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/**
 * A refusal belongs to its route, org (and team) and this admission: it is not asked again in this session, and the other
 * route's read, another org's and another team's go on.
 */
internal class BudgetClient(capabilities: Set<String>, viewer: Me, private val get: (String) -> NodeResponse) : BudgetReads {
    private val member = !viewer.isGuest
    private val teamsOffered = member && "budget" in capabilities
    private val unitsOffered = member && "unitBudgets" in capabilities
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun team(org: String, team: String): BudgetRead<TeamBudget> = guarded {
        val path = "/api/orgs/${pathId(org)}/teams/${pathId(team)}/budget"
        if (!teamsOffered || pathId(org) !in orgs) BudgetRead.Denied else answer(path) { readTeamBudget(it) }
    }

    override fun units(org: String): BudgetRead<UnitBudgets> = guarded {
        val id = pathId(org)
        if (!unitsOffered || id !in orgs) BudgetRead.Denied else answer("/api/orgs/$id/budget") { readUnitBudgets(it, id) }
    }

    private fun <T> guarded(read: () -> BudgetRead<T>): BudgetRead<T> =
        try { read() } catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }

    private fun <T> answer(path: String, reader: (String) -> T): BudgetRead<T> {
        if (path in denied.get()) return BudgetRead.Denied
        val response = get(path)
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + path }; BudgetRead.Denied }
            in 300..399, 401 -> BudgetRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> BudgetRead.Ready(reader(response.body))
            else -> BudgetRead.Failed(Failure.REJECTED)
        }
    }
}
