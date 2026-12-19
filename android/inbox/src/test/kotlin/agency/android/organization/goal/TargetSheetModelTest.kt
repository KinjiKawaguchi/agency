package agency.android.organization.goal

import agency.android.client.organization.ChartKpi
import agency.android.client.organization.ChartTarget
import agency.android.client.organization.KpiUnit
import agency.android.organization.OrganizationWords
import java.util.Locale
import agency.android.client.organization.targets.HeldTargetChange
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The rules of the sheet's draft, the web's own (`targetForm.ts`): the one form of a value, a calendar day, and an own target that is not changed is not a request. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class TargetSheetModelTest {
    @Test fun aValueInItsOneFormHasNoProblemAndATrailingZeroHasItsOwnHint() {
        for (value in listOf("0", "41.5", "-3", "1200000", "0.000001", "999999999999999")) assertNull(value, valueProblem(value))
        for (value in listOf("41.50", "1.0", "-2.10")) assertEquals(value, "goal.edit.valueTrailingZero", valueProblem(value))
        for (value in listOf("-0", "041", "1e3", "1,5", "abc", "1.", ".5", "1.1234567", "1".repeat(16))) assertEquals(value, "goal.edit.valueForm", valueProblem(value))
    }

    @Test fun aDraftIsARequestOnlyWhenItIsCompleteAndChanged() {
        val new = SheetMode.New(listOf(revenue))
        assertEquals(TargetRequest.Set("revenue", "3", "2027-01-31"), draftRequest(new, "revenue", "3", "2027-01-31"))
        assertNull(draftRequest(new, null, "3", "2027-01-31"))
        assertNull(draftRequest(new, "revenue", "3.0", "2027-01-31"))
        assertNull(draftRequest(new, "revenue", "3", "2027-02-29"))
        val own = SheetMode.Own(activation, ChartTarget("activation", "45", "2027-01-31"))
        assertNull(draftRequest(own, "activation", "45", "2027-01-31"))
        assertEquals(TargetRequest.Set("activation", "46", "2027-01-31"), draftRequest(own, "activation", "46", "2027-01-31"))
        assertEquals(TargetRequest.Set("activation", "45", "2027-02-01"), draftRequest(own, "activation", "45", "2027-02-01"))
    }

    private val en = OrganizationWords.forLanguage("en")
    private val format = GoalFormat(Locale.US, en)

    @Test fun aKpiInSecondsOpensWithTheCardsTextAndKeepsTheExactSecondsWhileItIsUntouched() {
        assertEquals("2d", ownValueText(response, "172800", format))
        assertEquals("48h", ownValueText(response, "171000", format))
        assertEquals("45", ownValueText(activation, "45", format))
        assertEquals("171000", valueSent(response, "48h", "171000", "48h", en))
        assertEquals("172800", valueSent(response, "2d", "172800", "48h", en))
        assertEquals("86400", valueSent(response, "1d", "171000", "48h", en))
        assertEquals("5400", valueSent(response, "1h30m", null, "", en))
        assertNull(valueSent(response, "5400", "171000", "48h", en))
        assertEquals("45.5", valueSent(activation, "45.5", "45", "45", en))
    }

    @Test fun aKpiInSecondsSaysHowADurationIsWrittenAndOtherKpisSayTheirForm() {
        assertNull(valueProblemOf(response, "", null))
        assertNull(valueProblemOf(response, "1h30m", "5400"))
        assertEquals("goal.edit.valueDuration", valueProblemOf(response, "5400", null))
        assertEquals("goal.edit.valueDuration", valueProblemOf(response, "2 days", null))
        assertEquals("goal.edit.valueForm", valueProblemOf(activation, "2d", "2d"))
        assertEquals("goal.edit.valueTrailingZero", valueProblemOf(activation, "41.50", "41.50"))
        assertNull(valueProblemOf(null, "", null))
    }

    @Test fun aSecondsKpiHasNoUnitBesideItsField() {
        assertNull(valueUnit(response))
        assertEquals("%", valueUnit(activation))
        assertEquals("×", valueUnit(ChartKpi("ratio", "Ratio", KpiUnit.RATIO, null)))
        assertEquals("JPY", valueUnit(revenue))
        assertNull(valueUnit(ChartKpi("n", "Count", KpiUnit.COUNT, null)))
    }

    @Test fun theChangeJustAskedForIsALineOfWhatWaits() {
        assertEquals(HeldTargetChange("received", "revenue", false, "3", "2027-01-31"), receiptOf(TargetRequest.Set("revenue", "3", "2027-01-31")))
        assertEquals(HeldTargetChange("received", "revenue", true), receiptOf(TargetRequest.Clear("revenue")))
    }
}
