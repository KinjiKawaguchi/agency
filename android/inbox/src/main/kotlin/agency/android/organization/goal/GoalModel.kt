package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.client.organization.outcomes.KpiInfo
import agency.android.client.organization.outcomes.Target

internal data class Goal(val kpi: KpiInfo, val own: Target?, val above: UpperTarget?)
internal data class UpperTarget(val unit: ChartUnit, val target: Target)

/** A nearest upper target is a reference. It never supplies this unit's own target. */
internal fun goalsOf(chart: OrganizationChart, unit: String): List<Goal> {
    val units = chart.units.associateBy { it.id }
    val selected = units[unit] ?: return emptyList()
    val above = generateSequence(selected.parent?.let(units::get)) { it.parent?.let(units::get) }
        .take(chart.units.size).takeWhile { it.id != unit }.distinctBy { it.id }.toList()
    return chart.kpis.orEmpty().mapNotNull { kpi ->
        val own = selected.targets?.find { it.kpi == kpi.id }
        val nearest = above.firstNotNullOfOrNull { parent ->
            parent.targets?.find { it.kpi == kpi.id }?.let { UpperTarget(parent, it) }
        }
        if (own == null && nearest == null) null else Goal(kpi, own, nearest)
    }
}
