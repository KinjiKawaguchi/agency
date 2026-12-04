package agency.android.client.organization.outcomes

import agency.android.client.node.*
import agency.android.client.organization.state.wireInstant
import kotlinx.serialization.json.*
import java.time.LocalDate

internal fun readOutcomes(body: String, org: String): Outcomes {
    val raw = decode<JsonObject>(body)
    requireNode(raw.kpiText("org") == org && raw.kpiNumber("days") == 90.0)
    val from = raw.kpiDate("from")
    val until = raw.kpiDate("until")
    requireNode(LocalDate.parse(until).minusDays(89).toString() == from)
    requireNode(wireInstant(raw.kpiText("generatedAt")) != null)
    val series = raw.kpiArray("series").map { readSeries(it.kpiObject(), from, until) }
    requireNode(series.map { it.kpi.id }.distinct().size == series.size)
    return Outcomes(org, 90, from, until, series)
}

private fun readSeries(raw: JsonObject, from: String, until: String): KpiSeries {
    val kpi = readKpi(raw["kpi"].kpiObject(), definition = false)
    val points = raw.kpiArray("points").map { point(it.kpiObject()) }
    requireNode(points.all { it.date >= from && it.date <= until })
    requireNode(points.zipWithNext().all { (before, after) -> before.date < after.date })
    val before = raw["before"]?.takeUnless { it == JsonNull }?.let { point(it.kpiObject()) }
    requireNode(before == null || before.date < from)
    return KpiSeries(kpi, points, before)
}
private fun point(raw: JsonObject): KpiPoint {
    val value = raw.kpiNumber("value")
    requireNode(kotlin.math.abs(value) <= 1e15)
    return KpiPoint(raw.kpiDate("date"), value)
}
