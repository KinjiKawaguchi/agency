package agency.android.client.organization.outcomes

import java.time.Instant
import java.time.OffsetDateTime
import java.time.format.DateTimeParseException

/**
 * For each entry of a history, whether a later entry for the same KPI and day has replaced it: the first stays in the history, and the later one wins in every reading. Times are
 * compared as instants (`…:05.5Z` is after `…:05Z`, which a comparison of the texts does not say). An entry whose time is not one neither replaces nor is replaced.
 */
fun replacedIn(entries: List<NumberEntry>): List<Boolean> {
    val times = entries.map { instantOf(it.enteredAt) }
    val latest = HashMap<Pair<String, String>, Instant>()
    entries.forEachIndexed { index, entry ->
        val at = times[index] ?: return@forEachIndexed
        latest.merge(entry.kpi to entry.date, at) { known, now -> if (now.isAfter(known)) now else known }
    }
    return entries.mapIndexed { index, entry -> times[index]?.let { at -> latest[entry.kpi to entry.date]?.isAfter(at) } ?: false }
}

private fun instantOf(text: String): Instant? = try { OffsetDateTime.parse(text).toInstant() } catch (_: DateTimeParseException) { null }
