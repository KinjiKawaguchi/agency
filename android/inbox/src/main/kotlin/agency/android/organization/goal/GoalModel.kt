package agency.android.organization.goal

import agency.android.client.organization.*

/** The nearest target for a KPI among the units above one: a reference, never the unit's own. */
internal data class TargetAbove(val unit: ChartUnit, val target: ChartTarget)

/** What one KPI is to a unit: the unit's own target for it, and the nearest one above. */
internal data class Goal(val kpi: ChartKpi, val own: ChartTarget?, val above: TargetAbove?)

/** The units above one, nearest first. The chart lists a parent before the units in it, so the climb ends. */
private fun unitsAbove(chart: OrganizationChart, unit: ChartUnit): List<ChartUnit> {
    val byId = chart.units.associateBy { it.id }
    return generateSequence(unit.parent?.let(byId::get)) { it.parent?.let(byId::get) }.toList()
}

/**
 * The KPIs that this unit or a unit above it has a target for, in the order the chart lists the KPIs. A KPI that only a unit above has a
 * target for is listed with no target of its own: a unit does not inherit one.
 */
internal fun goalsOf(chart: OrganizationChart, unitId: String): List<Goal> {
    val unit = chart.units.find { it.id == unitId } ?: return emptyList()
    val above = unitsAbove(chart, unit)
    return chart.kpis.mapNotNull { kpi ->
        val own = unit.targets.find { it.kpi == kpi.id }
        val nearest = above.firstNotNullOfOrNull { one -> one.targets.find { it.kpi == kpi.id }?.let { TargetAbove(one, it) } }
        if (own == null && nearest == null) null else Goal(kpi, own, nearest)
    }
}
