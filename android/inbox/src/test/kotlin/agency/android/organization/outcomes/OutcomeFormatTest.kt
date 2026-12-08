package agency.android.organization.outcomes

import agency.android.client.organization.KpiUnit
import agency.android.client.organization.outcomes.OutcomeKpi
import agency.android.organization.OrganizationWords
import java.text.Normalizer
import java.time.LocalDate
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A figure and a change are written in the KPI's own unit, as the web's `results/format.ts`; the language changes the writing, never the currency or the amount. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class OutcomeFormatTest {
    private val en = OutcomeFormat(Locale.US, OrganizationWords.forLanguage("en"))
    private val ja = OutcomeFormat(Locale.JAPAN, OrganizationWords.forLanguage("ja"))
    /** Which yen sign a language puts before an amount, and its width, is the platform's. */
    private fun plainOf(text: String) = Normalizer.normalize(text, Normalizer.Form.NFKC)
    private fun digitsOf(text: String) = text.filter { it.isDigit() || it == ',' || it == '.' }
    private fun kpi(unit: KpiUnit, currency: String? = null) = OutcomeKpi("k", "K", unit, currency, null)

    @Test fun aCurrencyThatIsNotACodeIsShownWithoutCharactersThatDoNotPrint() {
        val hidden = kpi(KpiUnit.MONEY, "U\u200BSD")
        for (shown in listOf(en.value(hidden, 10.0), en.axis(hidden, 10.0), ja.value(hidden, 10.0))) {
            assertTrue("$shown", shown.none { it == '\u200B' })
            assertTrue("$shown", shown.contains("U?SD"))
        }
    }

    @Test fun aFigureIsInItsUnit() {
        assertEquals("¥1,350,000", plainOf(en.value(revenue, 1_350_000.0)))
        assertEquals("41.5%", en.value(activation, 41.5))
        assertEquals("1.5×", en.value(kpi(KpiUnit.RATIO), 1.5))
        assertEquals("1,234", en.value(kpi(KpiUnit.COUNT), 1234.0))
        assertEquals("3h", en.value(leadTime, 10_800.0))
        assertEquals("−45m", en.value(leadTime, -2700.0))
    }

    @Test fun theSameKpiHasTheSameCurrencyAndAmountInEveryLanguage() {
        for (number in listOf(1_350_000.0, 0.0, 12.5)) {
            val shown = listOf(en, ja).map { plainOf(it.value(revenue, number)) }
            assertTrue(shown.toString(), shown.all { it.contains("¥") })
            assertEquals(shown.toString(), 1, shown.map(::digitsOf).distinct().size)
        }
        for (format in listOf(en, ja)) assertEquals("$120.00", plainOf(format.value(balance, 120.0)))
    }

    @Test fun aChangeHasASignAndAPercentChangesIsInPoints() {
        assertEquals("+¥150,000", plainOf(en.change(revenue, 150_000.0)))
        assertEquals("\u22121.7 points", en.change(activation, -1.7))
        assertEquals("\u22123.5ポイント", ja.change(activation, -3.5))
        assertEquals("+4ポイント", ja.change(activation, 4.0))
        assertEquals("+1.2×", en.change(kpi(KpiUnit.RATIO), 1.2))
    }

    /** The web's `formatKpiChange` writes a fall with U+2212, not a hyphen. */
    @Test fun aFallIsWrittenWithTheMinusSignNotAHyphen() {
        assertTrue(en.change(revenue, -150_000.0).startsWith("\u2212"))
        assertTrue(ja.change(activation, -1.0).startsWith("\u2212"))
        assertTrue(en.change(activation, -1.0).none { it == '-' })
    }

    @Test fun aChangeThatIsWrittenAsZeroHasNoSignAndIsNoChange() {
        assertEquals("0 points", en.change(activation, 0.004))
        assertTrue(en.isNoChange(activation, 0.004))
        assertTrue(en.isNoChange(revenue, 0.4))
        assertFalse(en.isNoChange(activation, 0.4))
        assertFalse(en.isNoChange(revenue, 1.0))
    }

    @Test fun anAxisUsesTheShortFormWhereRoomIsShort() {
        assertEquals("¥2M", plainOf(en.axis(revenue, 2_000_000.0)))
        assertEquals("1.2K", en.axis(kpi(KpiUnit.COUNT), 1234.0))
        assertEquals("50%", en.axis(activation, 50.0))
        assertEquals("¥0", plainOf(en.axis(revenue, 0.0)))
    }

    @Test fun aDayIsWrittenShort() {
        assertEquals("Nov 20", en.day(LocalDate.parse("2026-11-20")))
        assertEquals("11月20日", ja.day(LocalDate.parse("2026-11-20")))
    }
}
