package agency.android.client.organization.kpis

import agency.android.client.node.Failure
import agency.android.client.organization.changes.OrgChangeWrite

/** What a new KPI can be measured in. [USD] is money in US dollars. */
enum class NewKpiUnit { PERCENT, COUNT, USD, SECONDS }

/** What the owner says of a new KPI: its name, what it is measured in, and whether a higher number is the better one. */
data class NewKpi(val label: String, val unit: NewKpiUnit, val isHigherBetter: Boolean)

/** A new KPI that waits for the root key, by the name it asks for. */
data class HeldKpi(val id: String, val label: String)

/** [Denied] is the node's or the app's no (not the owner of this org's root): nothing is offered, and nothing is said. */
sealed interface HeldKpisRead {
    data class Ready(val held: List<HeldKpi>) : HeldKpisRead
    data object Denied : HeldKpisRead
    data class Failed(val reason: Failure) : HeldKpisRead
}

/**
 * The owner's addition of a KPI to an org (`docs/protocol.md`, "A KPI, from the owner's client"): asked of the node that holds the org's root key, which holds it for the root key to
 * sign. Only the owner's session toward a node that lists `kpiChanges` has one; the app never signs the change.
 */
interface OrgKpiAdds {
    fun held(org: String): HeldKpisRead
    fun add(org: String, kpi: NewKpi): OrgChangeWrite
}
