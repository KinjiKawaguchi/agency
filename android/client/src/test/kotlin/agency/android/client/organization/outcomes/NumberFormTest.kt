package agency.android.client.organization.outcomes

import java.math.BigDecimal
import java.time.LocalDate
import org.junit.Assert.*
import org.junit.Test

/** What a person typed is checked against the node's own bounds, on the node's day and never the phone's. */
class NumberFormTest {
    private val today = LocalDate.of(2026, 12, 4)

    private fun check(value: String, date: LocalDate = today) = checkNumber("revenue", date, value, today)

    @Test fun aDayIsAtMostOneDayAheadOfTheNodesToday() {
        assertTrue(check("1", today.plusDays(1)) is NumberCheck.Valid)
        assertEquals(NumberCheck.Invalid(NumberProblem.DATE), check("1", today.plusDays(2)))
    }

    @Test fun aDayIsNotOlderThanTenYears() {
        assertTrue(check("1", LocalDate.of(2016, 12, 4)) is NumberCheck.Valid)
        assertEquals(NumberCheck.Invalid(NumberProblem.DATE), check("1", LocalDate.of(2016, 12, 3)))
    }

    @Test fun theDaysThatMayBeEnteredAreTheOnesTheCheckTakes() {
        val days = enterableDays(today)
        assertEquals(LocalDate.of(2016, 12, 4), days.start)
        assertEquals(LocalDate.of(2026, 12, 5), days.endInclusive)
    }

    @Test fun aDayThatIsWrongIsSaidBeforeANumberThatIsWrong() {
        assertEquals(NumberCheck.Invalid(NumberProblem.DATE), check("not a number", today.plusDays(9)))
    }

    @Test fun aNumberIsDigitsASignAndAPoint() {
        for (written in listOf("12.5", "+3", ".5", "5.", "-1.25", "  7  ", "0", "-0", "007")) assertTrue(written, check(written) is NumberCheck.Valid)
        for (written in listOf("", " ", "1e3", "0x1F", "Infinity", "NaN", "1,000", "--1", "1.2.3", "1 000", "１２", ".", "+", "5-")) {
            assertEquals(written, NumberCheck.Invalid(NumberProblem.VALUE), check(written))
        }
    }

    @Test fun aNumberIsAtMostAQuadrillionInSize() {
        assertTrue(check("1000000000000000") is NumberCheck.Valid)
        assertTrue(check("-1000000000000000") is NumberCheck.Valid)
        assertTrue(check("1000000000000000.0") is NumberCheck.Valid)
        assertEquals(NumberCheck.Invalid(NumberProblem.VALUE), check("1000000000000000.01"))
        assertEquals(NumberCheck.Invalid(NumberProblem.VALUE), check("-1000000000000001"))
    }

    @Test fun aTextOfMoreThanSixtyFourCharactersIsNotAFigure() {
        assertTrue(check("0".repeat(64)) is NumberCheck.Valid)
        assertEquals(NumberCheck.Invalid(NumberProblem.VALUE), check("0".repeat(65)))
    }

    @Test fun theInputIsTheKpiTheDayAndTheNumberAsWritten() {
        val valid = check("12.50", LocalDate.of(2026, 12, 3)) as NumberCheck.Valid
        assertEquals("revenue", valid.input.kpi)
        assertEquals(LocalDate.of(2026, 12, 3), valid.input.date)
        assertEquals(BigDecimal("12.50"), valid.input.value)
    }
}
