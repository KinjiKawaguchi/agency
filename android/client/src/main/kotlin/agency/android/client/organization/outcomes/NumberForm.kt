package agency.android.client.organization.outcomes

import java.math.BigDecimal
import java.time.LocalDate

enum class NumberProblem { DATE, VALUE }

sealed interface NumberCheck {
    data class Valid(val input: NumberInput) : NumberCheck
    data class Invalid(val problem: NumberProblem) : NumberCheck
}

// Digits, a sign and a point: `1e3`, `0x1F` and `Infinity` are not what is meant by a figure typed here.
private val DECIMAL = Regex("[+-]?(\\d+\\.?\\d*|\\.\\d+)")
/** The most a number is in size, for the node and for the app. */
internal val MOST_VALUE = BigDecimal("1e15")

/** No figure typed by a person is longer; the bound keeps a pasted text from being parsed as a number of any length. */
private const val MOST_CHARACTERS = 64

/** The days a number may be entered for: not more than one day ahead of the node's [today] and not older than ten years. */
fun enterableDays(today: LocalDate): ClosedRange<LocalDate> = today.minusYears(10)..today.plusDays(1)

/**
 * What was typed, checked as the node checks it (docs/protocol.md, "Outcomes") so that a mistake is said before it is sent: a day not more than one day ahead of the node's
 * [today] and not older than ten years, and a finite number of at most 1e15 in size. [today] is the node's day (the `until` of its numbers), never the phone's clock. The node
 * still decides; this only saves the round trip.
 */
fun checkNumber(kpi: String, date: LocalDate, value: String, today: LocalDate): NumberCheck {
    if (date !in enterableDays(today)) return NumberCheck.Invalid(NumberProblem.DATE)
    val written = value.trim()
    if (written.length > MOST_CHARACTERS || !DECIMAL.matches(written)) return NumberCheck.Invalid(NumberProblem.VALUE)
    val number = BigDecimal(written)
    if (number.abs() > MOST_VALUE) return NumberCheck.Invalid(NumberProblem.VALUE)
    return NumberCheck.Valid(NumberInput(kpi, date, number))
}
