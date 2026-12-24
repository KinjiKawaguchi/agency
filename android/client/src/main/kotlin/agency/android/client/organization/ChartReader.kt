package agency.android.client.organization

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/** Reads the tree fields, the KPIs that a target names, and each unit's own targets. The KPIs' numbers are not in the chart. */
internal fun readChart(body: String): OrganizationChart {
    val raw = decode<JsonObject>(body)
    val chart = OrganizationChart(raw.text("org"), shownLabel(raw.text("label")), raw.count("version", 1),
        raw.optionalCount("shape", 1), raw.optionalText("head"), raw.optionalText("viewer"),
        raw.array("units").map { unit(it.obj()) }, raw.array("members").map { member(it.obj()) },
        raw.optionalArray("kpis").map { readKpi(it.obj()) },
        if ("seats" in raw) raw.array("seats").map { seat(it.obj()) } else null)
    checkLinks(chart)
    return chart
}

/** A KPI as the chart and the definition write it: `{ id, label, kind, unit, currency?, goodWhen }`, of which the screens read the id, the label and how a value is written. */
internal fun readKpi(raw: JsonObject): ChartKpi {
    val unit = when (raw.text("unit")) {
        "money" -> KpiUnit.MONEY
        "percent" -> KpiUnit.PERCENT
        "count" -> KpiUnit.COUNT
        "ratio" -> KpiUnit.RATIO
        "seconds" -> KpiUnit.SECONDS
        else -> KpiUnit.UNKNOWN
    }
    return ChartKpi(raw.text("id"), shownLabel(raw.text("label")), unit, raw.optionalText("currency"))
}

/** A decimal text in its one form: an optional `-`, 1 to 15 integer digits with no leading zero, and up to 6 decimals, the last not 0. */
internal val TARGET_VALUE = Regex("-?(0|[1-9][0-9]{0,14})(\\.[0-9]{0,5}[1-9])?")

private fun target(raw: JsonObject): ChartTarget {
    val value = raw.text("value")
    val by = raw.text("by")
    requireNode(TARGET_VALUE.matches(value) && value != "-0" && isCalendarDay(by))
    return ChartTarget(raw.text("kpi"), value, by)
}

internal fun isCalendarDay(text: String): Boolean = text.length == 10 &&
    try { java.time.LocalDate.parse(text); true } catch (_: java.time.format.DateTimeParseException) { false }

/** The custodies this client knows; one of a later release is left out, as the node leaves it out. */
private val CUSTODIES = listOf("hardware", "browser", "file")

private fun talkCustody(team: JsonObject): List<String>? {
    if ("talkCustody" !in team) return null
    val listed = team.array("talkCustody").map { it.text() }
    return CUSTODIES.filter { it in listed }
}

private fun unit(raw: JsonObject): ChartUnit {
    val holds = raw.getValueOrFail("holds").obj()
    return ChartUnit(raw.text("id"), shownLabel(raw.text("label")), raw.optionalText("parent"),
        raw.optionalText("head"), raw["team"]?.obj()?.let { ChartTeam(it.text("node"), talkCustody(it)) },
        ChartHolds(holds.count("people"), holds.count("agents")), raw.optionalCount("waiting"),
        raw["runtimeLead"]?.obj()?.let { ChartRuntimeLead(shownLabel(it.text("name")), it.optionalText("party")) },
        raw.optionalArray("targets").map { target(it.obj()) })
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

private fun seat(raw: JsonObject) = ChartSeat(raw.text("id"), shownLabel(raw.text("label")), raw.optionalText("unit"))

private fun checkLinks(chart: OrganizationChart) {
    val units = chart.units.associateBy { it.id }
    val members = chart.members.associateBy { it.id }
    val positions = chart.units.mapIndexed { index, unit -> unit.id to index }.toMap()
    requireNode(units.size == chart.units.size && members.size == chart.members.size)
    val kpis = chart.kpis.map { it.id }.toSet()
    requireNode(kpis.size == chart.kpis.size)
    chart.units.forEachIndexed { index, unit ->
        requireNode(unit.parent == null || positions[unit.parent]?.let { it < index } == true)
        requireNode(unit.head == null || unit.head in members)
        requireNode(unit.targets.all { it.kpi in kpis } && unit.targets.map { it.kpi }.toSet().size == unit.targets.size)
    }
    chart.members.forEach { member ->
        requireNode(member.unit == null || member.unit in units)
        requireNode(member.reportsTo == null || (member.reportsTo in members && member.reportsTo != member.id))
        requireNode(member.heads.all { it in units })
        requireNode(member.team == null || units[member.team]?.team != null)
    }
    chart.seats?.let { seats ->
        requireNode(seats.map { it.id }.toSet().size == seats.size)
        requireNode(seats.all { it.unit == null || it.unit in units })
    }
    requireNode(chart.head == null || chart.head in members)
    requireNode(chart.viewer == null || members[chart.viewer]?.kind == ChartMemberKind.PERSON)
}

private fun JsonElement.obj(): JsonObject = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.getValueOrFail(key: String) = this[key] ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.array(key: String) = getValueOrFail(key) as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.optionalArray(key: String): JsonArray = if (key in this) array(key) else JsonArray(emptyList())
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
