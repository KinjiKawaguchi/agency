package agency.android.organization.goal

import agency.android.client.organization.ChartKpi
import agency.android.client.organization.KpiUnit
import agency.android.organization.OrganizationWords
import agency.android.organization.tasks.progress.formatDuration
import android.text.format.DateFormat
import java.math.BigDecimal
import java.text.NumberFormat
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Currency
import java.util.Locale

/**
 * A target's figure in its KPI's unit, as the web's `formatKpiValue`: money in its own currency with that currency's decimals (and never
 * converted), a percent as a number of percent, a ratio as a multiple, seconds as a span, a count (or a unit this app does not know) as a
 * plain number. A currency code that is not one is shown as a plain number with the code beside it. The definition holds the figure as a
 * decimal text of at most 21 digits; it is shown as a number, which is exact to about 15 significant digits.
 */
internal class GoalFormat(private val locale: Locale, private val words: OrganizationWords) {
    private val plain = NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 2 }
    private val days = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "yMMMd"), locale)

    fun value(kpi: ChartKpi, text: String): String {
        val number = BigDecimal(text).toDouble()
        return when (kpi.unit) {
            KpiUnit.MONEY -> money(number, kpi.currency)
            KpiUnit.PERCENT -> plain.format(number) + "%"
            KpiUnit.RATIO -> plain.format(number) + "×"
            KpiUnit.SECONDS -> if (number < 0) "−" + formatDuration(Math.round(-number), words) else formatDuration(Math.round(number), words)
            KpiUnit.COUNT, KpiUnit.UNKNOWN -> plain.format(number)
        }
    }

    /** The deadline as a calendar day with its year, as the web's `calendarDate`. */
    fun day(date: String): String = LocalDate.parse(date).format(days)

    private fun money(number: Double, code: String?): String {
        if (code == null) return plain.format(number)
        val currency = try { Currency.getInstance(code) } catch (_: IllegalArgumentException) { return "${plain.format(number)} $code" }
        // The currency's own decimals (yen has none), whatever the language's currency format starts from.
        val decimals = currency.defaultFractionDigits.takeIf { it >= 0 } ?: 2
        return NumberFormat.getCurrencyInstance(locale).apply {
            this.currency = currency
            minimumFractionDigits = decimals
            maximumFractionDigits = decimals
        }.format(number)
    }
}
