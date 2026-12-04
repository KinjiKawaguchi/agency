package agency.android.client.organization

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/** A malformed target or unresolved KPI refuses the chart, never becoming an empty goal. */
internal fun readChart(body: String): OrganizationChart {
    val raw = decode<JsonObject>(body)
    val chart = OrganizationChart(raw.text("org"), shownLabel(raw.text("label")), raw.count("version", 1),
        raw.optionalCount("shape", 1), raw.optionalText("head"), raw.optionalText("viewer"),
        raw.array("units").map { unit(it.obj()) }, raw.array("members").map { member(it.obj()) }, chartKpis(raw))
    checkLinks(chart)
    checkTargets(chart)
    return chart
}

private fun unit(raw: JsonObject): ChartUnit {
    val holds = raw.getValueOrFail("holds").obj()
    return ChartUnit(raw.text("id"), shownLabel(raw.text("label")), raw.optionalText("parent"),
        raw.optionalText("head"), raw["team"]?.obj()?.let { ChartTeam(it.text("node")) },
        ChartHolds(holds.count("people"), holds.count("agents")), raw.optionalCount("waiting"),
        raw["runtimeLead"]?.obj()?.let { ChartRuntimeLead(shownLabel(it.text("name")), it.optionalText("party")) }, chartTargets(raw))
}

private fun member(raw: JsonObject): ChartMember {
    val kind = when (raw.text("kind")) {
        "person" -> ChartMemberKind.PERSON
        "agent" -> ChartMemberKind.AGENT
        else -> throw NodeFailure(Failure.INVALID_RESPONSE)
    }
    val role = raw.optionalText("role")
    requireNode(role == null || (kind == ChartMemberKind.PERSON && role in setOf("member", "answerer")))
    return ChartMember(raw.text("id"), shownLabel(raw.text("label")), kind, role, raw.optionalText("unit"),
        raw.optionalText("reportsTo"), raw.array("heads").map { it.text() }, raw.optionalText("team"))
}

private fun checkLinks(chart: OrganizationChart) {
    val units = chart.units.associateBy { it.id }
    val members = chart.members.associateBy { it.id }
    val positions = chart.units.mapIndexed { index, unit -> unit.id to index }.toMap()
    requireNode(units.size == chart.units.size && members.size == chart.members.size)
    chart.units.forEachIndexed { index, unit ->
        requireNode(unit.parent == null || positions[unit.parent]?.let { it < index } == true)
        requireNode(unit.head == null || unit.head in members)
    }
    chart.members.forEach { member ->
        requireNode(member.unit == null || member.unit in units)
        requireNode(member.reportsTo == null || (member.reportsTo in members && member.reportsTo != member.id))
        requireNode(member.heads.all { it in units })
        requireNode(member.team == null || units[member.team]?.team != null)
    }
    requireNode(chart.head == null || chart.head in members)
    requireNode(chart.viewer == null || members[chart.viewer]?.kind == ChartMemberKind.PERSON)
}

private fun JsonElement.obj(): JsonObject = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.getValueOrFail(key: String) = this[key] ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.array(key: String) = getValueOrFail(key) as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonElement.text(): String {
    val value = this as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value.isString && value.content.isNotEmpty())
    return value.content
}
private fun JsonObject.text(key: String) = getValueOrFail(key).text()
private fun JsonObject.optionalText(key: String) = this[key]?.text()
private fun JsonObject.optionalCount(key: String, minimum: Long = 0) = if (key in this) count(key, minimum) else null
private fun JsonObject.count(key: String, minimum: Long = 0): Long {
    val raw = getValueOrFail(key) as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val count = try { raw.content.toBigDecimal().longValueExact() }
        catch (_: NumberFormatException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
        catch (_: ArithmeticException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
    requireNode(count >= minimum)
    return count
}
