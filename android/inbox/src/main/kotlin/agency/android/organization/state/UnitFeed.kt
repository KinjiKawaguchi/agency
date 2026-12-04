package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*

internal data class UnitAgent(val member: ChartMember, val state: AgentState?)
internal fun teamsUnder(chart: OrganizationChart, unit: String): List<ChartUnit> = emptyList()
internal fun agentsUnder(chart: OrganizationChart, unit: String,
    readings: Map<String, UnitRead<List<AgentState>>>): List<UnitAgent> = emptyList()
internal data class FlowReading(val answer: UnitRead<ActivityPage>? = null, val events: List<UnitEvent> = emptyList()) {
    val stopped: Boolean get() = false
    fun answered(next: UnitRead<ActivityPage>): FlowReading = this
}
