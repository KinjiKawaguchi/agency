package agency.android.organization.budget

import android.icu.text.ListFormatter
import android.icu.text.MeasureFormat
import android.icu.util.Measure
import android.icu.util.MeasureUnit
import android.text.format.DateFormat
import java.text.NumberFormat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.roundToLong

/** The web's `fmt`: dollars as the reader's locale groups them, whole percents, a month and day, and a list of names. */
internal class BudgetFormat(private val locale: Locale, private val zone: ZoneId = ZoneId.systemDefault()) {
    private val numbers = NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 3 }
    private val days = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "MMMd"), locale)
    private val times = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "MMMdjmm"), locale)
    private val units = MeasureFormat.getInstance(locale, MeasureFormat.FormatWidth.WIDE)

    /** As the node gave it: a unit's amounts keep their cents. */
    fun money(amount: Double): String = "$" + numbers.format(amount)
    fun money(amount: Long): String = "$" + numbers.format(amount)
    /** Rounded to whole dollars, as the web draws a sum of the teams' spend. */
    fun wholeMoney(amount: Double): String = "$" + numbers.format(amount.roundToLong())
    fun percent(value: Double): String = "${value.roundToLong()}%"
    fun day(date: String): String = LocalDate.parse(date).format(days)
    fun percent(value: Int): String = "$value%"
    /** "Nov 25, 2:02 PM" in the reader's time zone, as the web's `fmt.dateTime`. */
    fun dateTime(at: Instant): String = at.atZone(zone).format(times)

    /** The time left, in at most two units ("3 days 2 hours", "40 minutes"), as the web's `fmt.remaining`. */
    fun remaining(until: Instant, now: Instant): String {
        val left = maxOf(0L, until.toEpochMilli() - now.toEpochMilli())
        val (big, small) = if (left >= DAY) Pair(MeasureUnit.DAY to DAY, MeasureUnit.HOUR to HOUR) else Pair(MeasureUnit.HOUR to HOUR, MeasureUnit.MINUTE to MINUTE)
        val bigCount = left / big.second
        val smallCount = left % big.second / small.second
        val parts = listOfNotNull(bigCount.takeIf { it > 0 }?.let { Measure(it, big.first) }, smallCount.takeIf { it > 0 }?.let { Measure(it, small.first) })
        return if (parts.isEmpty()) units.formatMeasures(Measure(if (left > 0) 1 else 0, MeasureUnit.MINUTE))
            else parts.joinToString(" ") { units.formatMeasures(it) }
    }

    /** British English joins the last name with "and" and no comma before it, as the web asks of `Intl.ListFormat`. */
    fun names(names: List<String>): String =
        ListFormatter.getInstance(if (locale.language == "en") Locale.UK else Locale.JAPANESE).format(names)
}

private const val MINUTE = 60_000L
private const val HOUR = 60 * MINUTE
private const val DAY = 24 * HOUR
