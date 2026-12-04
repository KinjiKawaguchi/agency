package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*

internal data class UnitAgent(val member: ChartMember, val state: AgentState?)

/** A direct caller may supply cycles or duplicate ids: every unit is visited at most once. */
internal fun unitsUnder(chart: OrganizationChart, unit: String): List<ChartUnit> {
    val byId = chart.units.groupBy { it.id }.mapValues { it.value.first() }
    val children = chart.units.groupBy { it.parent }
    var pending = listOf(unit)
    var seen = emptySet<String>()
    var result = emptyList<ChartUnit>()
    while (pending.isNotEmpty()) {
        val id = pending.first()
        pending = pending.drop(1)
        if (id in seen) continue
        seen = seen + id
        val found = byId[id] ?: continue
        result = result + found
        pending = children[id].orEmpty().map { it.id } + pending
    }
    return result
}

internal fun teamsUnder(chart: OrganizationChart, unit: String): List<ChartUnit> =
    unitsUnder(chart, unit).filter { it.team != null }

internal fun agentsUnder(chart: OrganizationChart, unit: String,
    readings: Map<String, UnitRead<List<AgentState>>>): List<UnitAgent> {
    val inside = unitsUnder(chart, unit).map { it.id }.toSet()
    return chart.members.filter { it.kind == ChartMemberKind.AGENT && it.unit in inside }.map { member ->
        val states = (readings[member.team] as? UnitRead.Ready)?.value
        UnitAgent(member, states?.find { it.id == member.id })
    }.sortedBy { when (it.state?.state) { "working" -> 0; "idle" -> 1; "away" -> 2; "unknown" -> 3; else -> 4 } }
}

/** A null answer is still being read; it never means an empty feed. */
internal data class FlowReading(val answer: UnitRead<ActivityPage>? = null, val events: List<UnitEvent> = emptyList()) {
    val stopped: Boolean get() = answer == UnitRead.Denied
    fun answered(next: UnitRead<ActivityPage>): FlowReading = copy(answer = next, events = when (next) {
        is UnitRead.Ready -> (events + next.value.events).distinctBy { it.id }.sortedBy { wireInstant(it.at) }.takeLast(1000)
        UnitRead.Denied -> emptyList()
        else -> events
    })
}
