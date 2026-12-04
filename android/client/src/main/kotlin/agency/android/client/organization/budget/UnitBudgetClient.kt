package agency.android.client.organization.budget

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/** Capabilities and refusal memory are per route, within one admitted home-node session. */
internal class UnitBudgetClient(private val capabilities: Set<String>, viewer: Me,
    private val get: (String) -> NodeResponse) : UnitBudgetReads {
    // The API currently admits owner sessions and guests; none of these routes admits a guest.
    private val owner = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun units(org: String): BudgetRead<UnitBudgets> = read(org, "unitBudgets", "budget") { readUnitBudgets(it, org) }
    override fun funding(org: String): BudgetRead<BudgetFunding> = read(org, "orgProgress", "progress?days=7", ::readBudgetFunding)
    override fun team(org: String, team: String): BudgetRead<TeamBudget> = try {
        val id = pathId(team)
        read(org, "budget", "teams/$id/budget", ::readTeamBudget)
    } catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }

    private fun <T> read(org: String, capability: String, suffix: String, parse: (String) -> T): BudgetRead<T> = try {
        val id = pathId(org)
        val route = "/api/orgs/$id/$suffix"
        if (!owner || capability !in capabilities || id !in orgs || route in denied.get()) BudgetRead.Denied
        else {
            val response = get(route)
            when (response.status) {
                403, 404 -> { denied.updateAndGet { it + route }; BudgetRead.Denied }
                in 300..399, 401 -> BudgetRead.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> BudgetRead.Ready(parse(response.body))
                else -> BudgetRead.Failed(Failure.REJECTED)
            }
        }
    } catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }
}
