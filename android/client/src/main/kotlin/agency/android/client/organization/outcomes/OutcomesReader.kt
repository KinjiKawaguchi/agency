package agency.android.client.organization.outcomes

import agency.android.client.node.*
import agency.android.client.organization.KpiUnit
import agency.android.client.organization.state.*
import agency.android.client.text.shownLabel
import java.time.LocalDate
import java.time.format.DateTimeParseException
import kotlinx.serialization.json.*

/**
 * Checked whole, as the web's `readOutcomes`: a number that is not a finite number, a list that is not a list or a day that is not a day of the
 * calendar refuses the answer; a unit or a `goodWhen` this app does not know does not (it is kept as unknown). Nothing is filled in.
 */
internal fun readOutcomes(body: String): Outcomes {
    val raw = decode<JsonObject>(body)
    val days = raw["days"].figure()
    requireNode(days == Math.rint(days) && days in 1.0..MOST_DAYS)
    return Outcomes(text(raw, "org"), days.toInt(), day(raw, "from"), day(raw, "until"), text(raw, "generatedAt"),
        raw.array("series").map { series(it.objectValue()) })
}

private const val MOST_DAYS = 90.0

private fun series(raw: JsonObject) = KpiSeries(kpi(raw["kpi"].objectValue()), raw.array("points").map { numberOnDay(it.objectValue()) },
    if (raw.has("before")) numberOnDay(raw["before"].objectValue()) else null,
    raw.present("unread") && raw.boolean("unread"),
    // A word this app does not know says nothing.
    word(raw, "uncounted").let { said -> Uncounted.entries.find { it.word == said } })

private fun kpi(raw: JsonObject): OutcomeKpi {
    val unit = when (word(raw, "unit")) {
        "money" -> KpiUnit.MONEY
        "percent" -> KpiUnit.PERCENT
        "count" -> KpiUnit.COUNT
        "ratio" -> KpiUnit.RATIO
        "seconds" -> KpiUnit.SECONDS
        else -> KpiUnit.UNKNOWN
    }
    val goodWhen = when (word(raw, "goodWhen")) {
        "higher" -> GoodWhen.HIGHER
        "lower" -> GoodWhen.LOWER
        else -> null
    }
    // A currency belongs to money alone.
    val currency = if (unit == KpiUnit.MONEY && raw.has("currency")) text(raw, "currency") else null
    return OutcomeKpi(text(raw, "id"), shownLabel(text(raw, "label")), unit, currency, goodWhen)
}

/** One number as the node answers a write or lists it: the KPI, the day, a finite number and the time it was entered. What the node says besides is not kept. */
internal fun readNumberEntry(raw: JsonObject) = NumberEntry(text(raw, "kpi"), day(raw, "date"), raw["value"].figure(), text(raw, "enteredAt"))

/** The most a history holds: the `limit` asked for. */
internal const val HISTORY_LIMIT = 100

/** The history of a KPI: a list of entries, newest first as the node gives it, and no more than were asked for. */
internal fun readNumberHistory(body: String): List<NumberEntry> {
    val list = runCatching { wireJson.parseToJsonElement(body) }.getOrNull() as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(list.size <= HISTORY_LIMIT)
    return list.map { readNumberEntry(it.objectValue()) }
}

private fun numberOnDay(raw: JsonObject) =
    NumberOnDay(day(raw, "date"), raw["value"].figure(), if (raw.has("note")) shownLabel(text(raw, "note")) else null)

/** A key the node left out or gave as null is absent, as the web reads it. */
private fun JsonObject.has(key: String) = this[key].let { it != null && it !is JsonNull }

/** A word the node may say that this app does not know: anything but a string is none. */
private fun word(raw: JsonObject, key: String): String? = (raw[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

private fun text(raw: JsonObject, key: String): String = raw.string(key).also { requireNode(it.isNotEmpty()) }

/** A day of the calendar: `2026-02-30` has the shape and is not one. */
private fun day(raw: JsonObject, key: String): String = text(raw, key).also {
    requireNode(it.length == 10 && try { LocalDate.parse(it); true } catch (_: DateTimeParseException) { false })
}

/** A finite number, written as a number. */
private fun JsonElement?.figure(): Double {
    val raw = this as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val number = raw.content.toDoubleOrNull() ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(number.isFinite())
    return number
}
