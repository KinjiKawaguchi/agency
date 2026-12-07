package agency.android.organization

import agency.android.client.organization.*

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
