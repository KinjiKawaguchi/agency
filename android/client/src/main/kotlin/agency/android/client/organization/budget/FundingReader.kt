package agency.android.client.organization.budget

import agency.android.client.node.*
import agency.android.client.organization.state.*
import kotlinx.serialization.json.*

private const val MOST_UTILIZATION = 1_000
private const val MOST_PROJECTED = 1_000_000

/** Checked whole, as the web's `readBudgetFunding`: a node, source or window the screen cannot read refuses the answer. */
internal fun readBudgetFunding(body: String): BudgetFunding {
    val raw = decode<JsonObject>(body)
    val thresholds = raw.array("thresholds").map {
        val one = it.objectValue()
        FundingThreshold(text(one, "source"), whole(one["sevenDayThreshold"], 100).also { value -> requireNode(value > 0) })
    }
    distinct(thresholds) { it.source }
    return BudgetFunding(readFundingOverview(raw["funding"].objectValue()), thresholds)
}

/** `GET /api/funding` read for its shape only: whether the owner's funding is there to show. */
internal fun readFundingAccess(body: String) { readFundingOverview(decode<JsonObject>(body)) }

private fun readFundingOverview(raw: JsonObject): List<NodeFunding> {
    val nodes = raw.array("nodes").map { node(it.objectValue()) }
    distinct(nodes) { it.origin }
    requireNode(nodes.count { it.isHome } == 1)
    return nodes
}

private fun node(raw: JsonObject): NodeFunding {
    val about = raw["node"].objectValue()
    val home = raw["isHome"] as? JsonPrimitive
    requireNode(home != null && !home.isString && home.booleanOrNull != null)
    val state = when (raw.string("state")) {
        "read" -> NodeFundingState.Read(raw.array("sources").map { source(it.objectValue()) }.also { sources -> distinct(sources) { it.id } })
        "notShown" -> NodeFundingState.NotShown
        "notOffered" -> NodeFundingState.NotOffered(text(raw, "release"))
        "unreachable" -> NodeFundingState.Unreachable.also { text(raw, "reason") }
        else -> throw NodeFailure(Failure.INVALID_RESPONSE)
    }
    return NodeFunding(text(about, "origin"), text(about, "label"), home!!.boolean, state)
}

private fun source(raw: JsonObject): FundingSource {
    val kind = FundingKind.entries.firstOrNull { it.wire == raw.string("kind") } ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val windows = raw.array("windows").map { window(it.objectValue()) }
    distinct(windows) { it.name.wire }
    val sameAs = raw.array("sameAs").map { val one = it.objectValue(); SameSource(text(one, "origin"), text(one, "source")) }
    return FundingSource(text(raw, "id"), text(raw, "label"), kind, windows, raw.optionalString("readAt")?.let(::time), sameAs)
}

private fun window(raw: JsonObject): UsageWindow {
    val name = WindowName.entries.firstOrNull { it.wire == raw.string("name") } ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(whole(raw["lengthHours"], name.hours) == name.hours)
    val forecast = raw["forecast"]?.let { forecast(it.objectValue()) }
    return UsageWindow(name, whole(raw["utilization"], MOST_UTILIZATION), time(raw.string("resetsAt")), forecast)
}

private fun forecast(raw: JsonObject): WindowForecast {
    val status = ForecastStatus.entries.firstOrNull { it.wire == raw.string("status") } ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val pace = raw["hasPace"]?.let { value ->
        requireNode(value is JsonPrimitive && !value.isString && value.booleanOrNull != null)
        (value as JsonPrimitive).boolean
    }
    return WindowForecast(whole(raw["projectedAtReset"], MOST_PROJECTED), status, raw.optionalString("fullAt")?.let(::time), pace)
}

private fun text(raw: JsonObject, key: String): String = raw.string(key).also { requireNode(it.isNotEmpty()) }

private fun time(value: String): String = value.also { requireNode(wireInstant(it) != null) }

/** A whole number from 0 to `most`, written as a number. */
private fun whole(value: JsonElement?, most: Int): Int {
    val raw = value as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val number = try { raw.content.toBigDecimal().intValueExact() }
        catch (_: NumberFormatException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
        catch (_: ArithmeticException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
    requireNode(number in 0..most)
    return number
}

private fun <T> distinct(values: List<T>, key: (T) -> String) = requireNode(values.map(key).distinct().size == values.size)
