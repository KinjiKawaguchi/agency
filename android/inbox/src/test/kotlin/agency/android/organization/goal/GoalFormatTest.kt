package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.organization.OrganizationWords
import java.text.Normalizer
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A target's figure in its KPI's own unit, and the deadline as a day with its year. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class GoalFormatTest {
    private val en = GoalFormat(Locale.US, OrganizationWords.forLanguage("en"))
    private val ja = GoalFormat(Locale.JAPAN, OrganizationWords.forLanguage("ja"))
    private fun kpi(unit: KpiUnit, currency: String? = null) = ChartKpi("k", "K", unit, currency)

    @Test fun moneyIsInItsOwnCurrencyWithThatCurrencysDecimals() {
        // Yen has no decimals; which sign the language puts before it is the platform's.
        assertTrue(en.value(kpi(KpiUnit.MONEY, "JPY"), "1200000").endsWith("1,200,000"))
        assertEquals("1,200,000", en.value(kpi(KpiUnit.MONEY, "JPY"), "1200000").filter { it.isDigit() || it == ',' || it == '.' })
        assertEquals("$1,200.50", en.value(kpi(KpiUnit.MONEY, "USD"), "1200.5"))
        assertEquals("€10.00", en.value(kpi(KpiUnit.MONEY, "EUR"), "10"))
    }

    /** A code that is not one is the definition's own text: it is shown as any label of the node is, never with a character that does not print. */
    @Test fun aCurrencyThatIsNotACodeIsShownWithoutCharactersThatDoNotPrint() {
        for (code in listOf("U\u200BSD", "US\u202ED", "\u0007EUR", "J\uD800PY")) {
            val shown = en.value(kpi(KpiUnit.MONEY, code), "10")
            assertTrue("$shown", shown.startsWith("10 "))
            assertTrue("$shown", shown.none { it == '\u200B' || it == '\u202E' || it == '\u0007' || it in '\uD800'..'\uDFFF' })
            assertTrue("$shown", shown.contains('?'))
        }
        assertEquals("10 XYZ", en.value(kpi(KpiUnit.MONEY, "XYZ"), "10"))
    }

    /** The KPI says the currency and the node the amount: the language changes how they are written (a yen sign's width, the separators), never which. */
    @Test fun theSameKpiShowsTheSameCurrencyAndAmountInEveryLanguage() {
        fun inBoth(kpi: ChartKpi, text: String, symbol: String, amount: String) = listOf(en, ja).forEach { format ->
            val shown = Normalizer.normalize(format.value(kpi, text), Normalizer.Form.NFKC)
            assertTrue("$shown has no $symbol", shown.contains(symbol))
            assertEquals(shown, amount, shown.filter { it.isDigit() || it == ',' || it == '.' })
        }
        inBoth(kpi(KpiUnit.MONEY, "JPY"), "1200000", "¥", "1,200,000")
        inBoth(kpi(KpiUnit.MONEY, "USD"), "1200.5", "$", "1,200.50")
        inBoth(kpi(KpiUnit.MONEY, "EUR"), "10", "€", "10.00")
    }

    @Test fun moneyWithNoUsableCurrencyIsAPlainNumberWithTheCodeBesideIt() {
        assertEquals("1,200.5", en.value(kpi(KpiUnit.MONEY), "1200.5"))
        assertEquals("12 ZZZZ", en.value(kpi(KpiUnit.MONEY, "ZZZZ"), "12"))
    }

    @Test fun percentRatioAndCountAreWrittenInTheirUnits() {
        assertEquals("41.5%", en.value(kpi(KpiUnit.PERCENT), "41.5"))
        assertEquals("120%", en.value(kpi(KpiUnit.PERCENT), "120"))
        assertEquals("-3%", en.value(kpi(KpiUnit.PERCENT), "-3"))
        assertEquals("1.5×", en.value(kpi(KpiUnit.RATIO), "1.5"))
        assertEquals("1,200", en.value(kpi(KpiUnit.COUNT), "1200"))
        assertEquals("0.12", en.value(kpi(KpiUnit.COUNT), "0.123456"))
    }

    @Test fun aUnitThisAppDoesNotKnowIsAPlainNumber() = assertEquals("7", en.value(kpi(KpiUnit.UNKNOWN), "7"))

    @Test fun secondsAreASpanInTheUnitThatReadsBestAndKeepTheirSign() {
        assertEquals("45m", en.value(kpi(KpiUnit.SECONDS), "2700"))
        assertEquals("1.5h", en.value(kpi(KpiUnit.SECONDS), "5400"))
        assertEquals("45分", ja.value(kpi(KpiUnit.SECONDS), "2700"))
        assertEquals("1.5時間", ja.value(kpi(KpiUnit.SECONDS), "5400"))
        assertEquals("3日", ja.value(kpi(KpiUnit.SECONDS), "259200"))
        assertEquals("−1.5時間", ja.value(kpi(KpiUnit.SECONDS), "-5400"))
    }

    @Test fun theDeadlineIsADayWithItsYear() {
        assertEquals("Mar 31, 2027", en.day("2027-03-31"))
        assertEquals("2027年3月31日", ja.day("2027-03-31"))
    }
}
