package agency.android.organization.budget

import android.icu.text.ListFormatter
import android.text.format.DateFormat
import java.text.NumberFormat
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.roundToLong

/** The web's `fmt`: dollars as the reader's locale groups them, whole percents, a month and day, and a list of names. */
internal class BudgetFormat(private val locale: Locale) {
    private val numbers = NumberFormat.getNumberInstance(locale).apply { maximumFractionDigits = 3 }
    private val days = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "MMMd"), locale)

    /** As the node gave it: a unit's amounts keep their cents. */
    fun money(amount: Double): String = "$" + numbers.format(amount)
    fun money(amount: Long): String = "$" + numbers.format(amount)
    /** Rounded to whole dollars, as the web draws a sum of the teams' spend. */
    fun wholeMoney(amount: Double): String = "$" + numbers.format(amount.roundToLong())
    fun percent(value: Double): String = "${value.roundToLong()}%"
    fun day(date: String): String = LocalDate.parse(date).format(days)
    /** British English joins the last name with "and" and no comma before it, as the web asks of `Intl.ListFormat`. */
    fun names(names: List<String>): String =
        ListFormatter.getInstance(if (locale.language == "en") Locale.UK else Locale.JAPANESE).format(names)
}
