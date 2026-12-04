package agency.android.client.organization

import agency.android.client.node.Failure
import agency.android.client.organization.outcomes.KpiInfo
import agency.android.client.organization.outcomes.Target

/** The fields the unit tree draws. Unknown counts and roles remain absent. */
data class OrganizationChart(val org: String, val label: String, val version: Long, val shape: Long?,
    val head: String?, val viewer: String?, val units: List<ChartUnit>, val members: List<ChartMember>, val kpis: List<KpiInfo>? = null)

data class ChartUnit(val id: String, val label: String, val parent: String?, val head: String?,
    val team: ChartTeam?, val holds: ChartHolds, val waiting: Long?, val runtimeLead: ChartRuntimeLead?, val targets: List<Target>? = null)
data class ChartTeam(val node: String)
data class ChartHolds(val people: Long, val agents: Long)
data class ChartRuntimeLead(val name: String, val party: String?)
data class ChartMember(val id: String, val label: String, val kind: ChartMemberKind, val role: String?,
    val unit: String?, val reportsTo: String?, val heads: List<String>, val team: String?)
enum class ChartMemberKind { PERSON, AGENT }
data class OrganizationRef(val id: String, val label: String)

/** A response outcome, not a loading state. An empty chart exists only inside Ready. */
sealed interface ChartRead {
    data class Ready(val chart: OrganizationChart) : ChartRead
    data object Unsupported : ChartRead
    data object Denied : ChartRead
    data class Failed(val reason: Failure) : ChartRead
}
