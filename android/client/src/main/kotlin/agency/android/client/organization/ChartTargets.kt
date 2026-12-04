package agency.android.client.organization

import agency.android.client.node.requireNode
import agency.android.client.organization.outcomes.*
import agency.android.client.organization.outcomes.Target
import kotlinx.serialization.json.*

internal fun chartKpis(raw: JsonObject): List<KpiInfo>? = if ("kpis" !in raw) null else
    raw.kpiArray("kpis").map { readKpi(it.kpiObject(), definition = true) }.also {
        requireNode(it.size <= 100 && it.map(KpiInfo::id).distinct().size == it.size)
    }

internal fun chartTargets(raw: JsonObject): List<Target>? = if ("targets" !in raw) null else
    raw.kpiArray("targets").map {
        val row = it.kpiObject()
        val value = row.kpiText("value")
        requireNode(Regex("(?!-0$)-?(?:0|[1-9][0-9]{0,14})(?:\\.[0-9]{0,5}[1-9])?").matches(value))
        Target(row.kpiText("kpi"), value, row.kpiDate("by"))
    }.also { requireNode(it.map(Target::kpi).distinct().size == it.size) }

internal fun checkTargets(chart: OrganizationChart) {
    val ids = chart.kpis.orEmpty().map { it.id }.toSet()
    val targets = chart.units.flatMap { it.targets.orEmpty() }
    requireNode(targets.size <= 1000 && targets.all { it.kpi in ids })
}
