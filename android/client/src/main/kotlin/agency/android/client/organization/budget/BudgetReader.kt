package agency.android.client.organization.budget

import agency.android.client.node.*
import agency.android.client.organization.state.*
import java.time.LocalDate
import java.time.format.DateTimeParseException
import kotlinx.serialization.json.*

/** The largest whole number the web reads exactly; a budget or a sum beyond it is not one a screen can show. */
private const val MOST_DOLLARS = 9_007_199_254_740_991L
private val ID = Regex("[a-z0-9][a-z0-9-]{0,39}")
private val WEEK = Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}")

/** Checked whole, as the web's `readBudget`: a spend that is not a number refuses the answer, for a bare 0 would say nothing was spent. */
internal fun readTeamBudget(body: String): TeamBudget {
    val raw = decode<JsonObject>(body)
    return TeamBudget(week(raw.string("weekStart")), part(raw["team"].objectValue()), part(raw["org"].objectValue()))
}

/** Checked whole, as the web's `readUnitBudgets`: the node's week, states, partial spends and absent budgets are kept as it gave them. */
internal fun readUnitBudgets(body: String, org: String): UnitBudgets {
    val raw = decode<JsonObject>(body)
    requireNode(raw.string("org") == org)
    val generatedAt = raw.string("generatedAt")
    requireNode(wireInstant(generatedAt) != null)
    val units = raw.array("units").map { row(it.objectValue(), total = false) }
    requireNode(units.map { it.unit }.distinct().size == units.size)
    return UnitBudgets(org, week(raw.string("weekStart")), generatedAt, row(raw["total"].objectValue(), total = true), units)
}

private fun part(raw: JsonObject) = BudgetPart(spend(raw["spentUsd"]), raw["capUsd"]?.let(::dollars), state(raw.string("state")), flag(raw["partial"]))

private fun row(raw: JsonObject, total: Boolean): UnitBudget {
    val unit = raw.optionalString("unit")?.also { requireNode(ID.matches(it)) }
    val capUsd = raw["capUsd"]?.let(::dollars)
    val givenUsd = raw["givenUsd"]?.let(::dollars)
    val exceeded = flag(raw["exceeded"])
    requireNode(if (total) unit == null && givenUsd == null && !exceeded else unit != null)
    // The node tells a state only against a budget, and finds a split exceeded only where both are there and the split is larger.
    requireNode((capUsd == null) == ("state" !in raw))
    requireNode(exceeded == (capUsd != null && givenUsd != null && givenUsd > capUsd))
    return UnitBudget(unit, spend(raw["spentUsd"]), capUsd, raw.optionalString("state")?.let(::state), flag(raw["partial"]), givenUsd, exceeded)
}

private fun week(value: String): String {
    requireNode(WEEK.matches(value))
    try { LocalDate.parse(value) } catch (_: DateTimeParseException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
    return value
}

private fun state(value: String): BudgetState = BudgetState.entries.firstOrNull { it.wire == value } ?: throw NodeFailure(Failure.INVALID_RESPONSE)

/** Only ever `true` when given. */
private fun flag(value: JsonElement?): Boolean {
    if (value == null) return false
    requireNode(value is JsonPrimitive && !value.isString && value.booleanOrNull == true)
    return true
}

private fun spend(value: JsonElement?): Double {
    val raw = value as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val amount = raw.doubleOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(amount.isFinite() && amount >= 0)
    return amount
}

private fun dollars(value: JsonElement): Long {
    val raw = value as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val amount = try { raw.content.toBigDecimal().longValueExact() }
        catch (_: NumberFormatException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
        catch (_: ArithmeticException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
    requireNode(amount in 0..MOST_DOLLARS)
    return amount
}
