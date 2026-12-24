package agency.android.client.organization

import agency.android.client.node.Failure

/**
 * The fields the unit tree and the targets draw. Unknown counts and roles remain absent. `kpis` lists the KPIs that a target of the
 * chart names; the node leaves it out when no unit has a target, and a node older than the field leaves it out always.
 * `seats` are the places no one has taken, in the definition's order: `null` when the node does not say them to this reader, which is not the same as there being none.
 */
data class OrganizationChart(val org: String, val label: String, val version: Long, val shape: Long?,
    val head: String?, val viewer: String?, val units: List<ChartUnit>, val members: List<ChartMember>,
    val kpis: List<ChartKpi> = emptyList(), val seats: List<ChartSeat>? = null)

/** A place that has a name and that no one has taken yet: no member. [unit] is the unit it is placed in; none for one placed in no unit. */
data class ChartSeat(val id: String, val label: String, val unit: String?)

/** `targets` are the unit's own, in the definition's order; absent when it has none. */
data class ChartUnit(val id: String, val label: String, val parent: String?, val head: String?,
    val team: ChartTeam?, val holds: ChartHolds, val waiting: Long?, val runtimeLead: ChartRuntimeLead?,
    val targets: List<ChartTarget> = emptyList())
/** [talkCustody] is who may write to the team's agents as the org's definition says it: none when the org says nothing, which is not the same as a list that lets nothing through. */
data class ChartTeam(val node: String, val talkCustody: List<String>? = null)
data class ChartHolds(val people: Long, val agents: Long)
data class ChartRuntimeLead(val name: String, val party: String?)
data class ChartMember(val id: String, val label: String, val kind: ChartMemberKind, val role: String?,
    val unit: String?, val reportsTo: String?, val heads: List<String>, val team: String?)
enum class ChartMemberKind { PERSON, AGENT }
data class OrganizationRef(val id: String, val label: String, val isRoot: Boolean? = null)

/** A response outcome, not a loading state. An empty chart exists only inside Ready. */
sealed interface ChartRead {
    data class Ready(val chart: OrganizationChart) : ChartRead
    data object Unsupported : ChartRead
    data object Denied : ChartRead
    data class Failed(val reason: Failure) : ChartRead
}

/** A measure the org states: what a target is said in. It holds no number. A [unit] this client does not know is [KpiUnit.UNKNOWN]. */
data class ChartKpi(val id: String, val label: String, val unit: KpiUnit, val currency: String?)
enum class KpiUnit { MONEY, PERCENT, COUNT, RATIO, SECONDS, UNKNOWN }

/** The value a KPI should reach by a deadline: [value] is the decimal text the definition holds and [by] a calendar day `YYYY-MM-DD`. */
data class ChartTarget(val kpi: String, val value: String, val by: String)
