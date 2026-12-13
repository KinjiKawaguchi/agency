package agency.android.settings.speed

import agency.android.client.metrics.BUCKET_BOUNDS_MS
import agency.android.client.metrics.Objective
import agency.android.client.metrics.ObjectiveState
import agency.android.client.text.shownLabel
import agency.android.settings.SettingsWords
import java.text.NumberFormat
import java.util.Locale

/** A duration as the web writes it: milliseconds below a second, seconds from it (`2.5`, `10`), a whole number without a decimal. */
fun durationText(ms: Double, words: SettingsWords, locale: Locale): String =
    if (ms >= 1000) words.text("speed.seconds", "count" to plain(ms / 1000.0)) else words.text("speed.ms", "count" to NumberFormat.getIntegerInstance(locale).format(Math.round(ms)))

private fun plain(value: Double): String = if (value == Math.floor(value)) value.toLong().toString() else value.toString()

/** A percentile as the web writes it: 「100 ミリ秒 以下」, or 「30 秒 より遅い」 for what fell beyond the last bound. */
fun boundText(bound: Bound, words: SettingsWords, locale: Locale): String = when (bound) {
    is Bound.AtMost -> words.text("speed.atMost", "value" to durationText(bound.ms.toDouble(), words, locale))
    Bound.Beyond -> words.text("speed.slowerThan", "value" to durationText(BUCKET_BOUNDS_MS.last().toDouble(), words, locale))
}

/** A route group by the name the web gives it, and by its own word (made printable) where the web has none. */
fun groupName(group: String, words: SettingsWords): String = words.textOrNull("speed.groups.names.$group") ?: shownLabel(group)

fun periodText(days: Int, words: SettingsWords): String = if (days == 1) words.text("speed.daysOne") else words.text("speed.days", "count" to days)

/** What the budget says of the in-node reads of the period: one verdict by the p95, or that none was measured. */
fun budgetVerdictText(reads: Row?, budgetMs: Double, words: SettingsWords, locale: Locale): String {
    val p95 = reads?.p95 ?: return words.text("speed.budget.noReads")
    val shown = boundText(p95, words, locale)
    return when (verdictOf(p95, budgetMs)) {
        Verdict.Within -> words.text("speed.budget.within", "bound" to shown)
        Verdict.Over -> words.text("speed.budget.over", "bound" to shown)
        else -> words.text("speed.budget.undetermined", "bound" to shown, "budget" to durationText(budgetMs, words, locale))
    }
}

/** What the node says of an objective: the target, its state and, when it measured one, the p95 it measured. */
data class ObjectiveLine(val target: String, val state: String, val measured: String?)

fun objectiveLine(objective: Objective, words: SettingsWords, locale: Locale): ObjectiveLine = ObjectiveLine(
    target = words.text("speed.objectives.target", "group" to groupName(objective.group, words), "bound" to boundText(Bound.AtMost(objective.p95Ms.toInt()), words, locale)),
    state = words.text("speed.objectives.states." + when (objective.state) {
        ObjectiveState.MET -> "met"
        ObjectiveState.NOT_MET -> "notMet"
        ObjectiveState.UNDETERMINED -> "undetermined"
        ObjectiveState.UNKNOWN -> "unknown"
    }),
    measured = objective.measuredP95Ms?.let { words.text("speed.objectives.measured", "value" to boundText(Bound.AtMost(it.toInt()), words, locale)) },
)
