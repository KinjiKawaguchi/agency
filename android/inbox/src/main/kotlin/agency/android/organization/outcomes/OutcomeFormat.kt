package agency.android.organization.outcomes

import agency.android.client.organization.KpiUnit
import agency.android.client.organization.outcomes.OutcomeKpi
import agency.android.organization.OrganizationWords
import agency.android.organization.goal.GoalFormat
import android.icu.text.CompactDecimalFormat
import android.text.format.DateFormat
import java.text.NumberFormat
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Currency
import java.util.Locale

/**
 * The org's numbers written as the web's `results/format.ts` does: a figure in its own unit (the target's writing), a change in that unit
 * with its sign, and the short form of the axis. The language changes how a figure is written, never its currency or amount.
 */
internal class OutcomeFormat(private val locale: Locale, words: OrganizationWords) {
    private val figures = GoalFormat(locale, words)
    private val plain = NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 2 }
    private val compact = CompactDecimalFormat.getInstance(locale, CompactDecimalFormat.CompactStyle.SHORT).apply { maximumFractionDigits = 1 }
    private val shortDays = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "MMMd"), locale)

    fun value(kpi: OutcomeKpi, number: Double): String = figures.figure(kpi.unit, kpi.currency, number)

    /** How large a change is, without its direction (4 points, 3, 1.2×), for a sentence that says the direction in words. */
    fun size(kpi: OutcomeKpi, change: Double): String = unsigned(kpi, Math.abs(change))

    /** A change in the KPI's own unit, with its sign: +4 points (of a percent), −3, +1.2×. */
    fun change(kpi: OutcomeKpi, change: Double): String {
        val shown = size(kpi, change)
        return (if (isWrittenAsZero(shown)) "" else if (change > 0) "+" else "−") + shown
    }

    /** Whether a change is written as 0 in the unit (a yen, or a percent to two decimals, rounds it away): it is then no movement. */
    fun isNoChange(kpi: OutcomeKpi, change: Double): Boolean = isWrittenAsZero(unsigned(kpi, Math.abs(change)))

    /** The ticks of an axis, where room is short: money and counts in the short form of the language (¥2M, 1.2K). */
    fun axis(kpi: OutcomeKpi, number: Double): String {
        val symbol = if (kpi.unit == KpiUnit.MONEY) kpi.currency?.let(::currencySymbol) else null
        return when {
            symbol != null -> symbol + compact.format(number)
            kpi.unit == KpiUnit.COUNT || kpi.unit == KpiUnit.UNKNOWN -> compact.format(number)
            else -> value(kpi, number)
        }
    }

    fun day(date: LocalDate): String = date.format(shortDays)

    private fun unsigned(kpi: OutcomeKpi, magnitude: Double): String =
        // The change of a percent KPI is a number of points, not a percent of a percent.
        if (kpi.unit == KpiUnit.PERCENT) plain.format(magnitude) + (if (locale.language == "ja") POINTS_JA else POINTS_EN) else value(kpi, magnitude)

    private fun isWrittenAsZero(shown: String) = shown.replace(POINTS_JA, "").replace(POINTS_EN, "").none { Character.digit(it, 10) in 1..9 }

    private fun currencySymbol(code: String): String? = try { Currency.getInstance(code).getSymbol(locale) } catch (_: IllegalArgumentException) { null }

    private companion object {
        const val POINTS_JA = "ポイント"
        const val POINTS_EN = " points"
    }
}
