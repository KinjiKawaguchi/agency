package agency.android.organization.goal

import agency.android.client.organization.ChartTarget
import org.junit.Assert.*
import org.junit.Test

class GoalModelTest {
    private val chart = goalChart()

    @Test fun aUnitListsTheKpisItOrAUnitAboveHasATargetForInTheChartsOrder() {
        assertEquals(listOf("revenue", "activation"), goalsOf(chart, "product").map { it.kpi.id })
        assertEquals(listOf("revenue", "activation"), goalsOf(chart, "dev").map { it.kpi.id })
    }

    @Test fun aTargetAboveIsAReferenceAndNeverTheUnitsOwn() {
        val dev = goalsOf(chart, "dev")
        assertNull(dev.first { it.kpi.id == "revenue" }.own)
        assertEquals("product", dev.first { it.kpi.id == "revenue" }.above?.unit?.id)
        assertEquals(ChartTarget("activation", "45", "2027-01-31"), dev.first { it.kpi.id == "activation" }.own)
        // The nearest target above, not the top one: Product also has one for activation.
        val app = goalsOf(chart, "app").first { it.kpi.id == "activation" }
        assertNull(app.own)
        assertEquals("dev", app.above?.unit?.id)
        assertEquals("45", app.above?.target?.value)
    }

    @Test fun aTopUnitHasNoReferenceAndAKpiNoUnitStatesIsLeftOut() {
        assertTrue(goalsOf(chart, "product").all { it.above == null })
        assertEquals(emptyList<Goal>(), goalsOf(chart, "lab"))
        assertTrue(goalsOf(chart, "product").none { it.kpi.id == "response" })
    }

    @Test fun aSiblingsTargetIsNotAReference() {
        assertEquals(listOf("revenue", "activation"), goalsOf(chart, "studio").map { it.kpi.id })
        assertNull(goalsOf(chart, "studio").first { it.kpi.id == "activation" }.own)
        assertEquals("product", goalsOf(chart, "studio").first { it.kpi.id == "activation" }.above?.unit?.id)
    }

    @Test fun aUnitTheChartDoesNotListHasNoGoals() = assertEquals(emptyList<Goal>(), goalsOf(chart, "missing"))
}
