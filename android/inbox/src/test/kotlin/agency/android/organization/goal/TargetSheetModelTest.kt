package agency.android.organization.goal

import agency.android.client.organization.ChartTarget
import agency.android.client.organization.targets.HeldTargetChange
import org.junit.Assert.*
import org.junit.Test

/** The rules of the sheet's draft, the web's own (`targetForm.ts`): the one form of a value, a calendar day, and an own target that is not changed is not a request. */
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

    @Test fun theChangeJustAskedForIsALineOfWhatWaits() {
        assertEquals(HeldTargetChange("received", "revenue", false, "3", "2027-01-31"), receiptOf(TargetRequest.Set("revenue", "3", "2027-01-31")))
        assertEquals(HeldTargetChange("received", "revenue", true), receiptOf(TargetRequest.Clear("revenue")))
    }
}
