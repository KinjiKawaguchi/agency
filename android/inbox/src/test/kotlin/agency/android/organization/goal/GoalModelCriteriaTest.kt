package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.client.organization.outcomes.*
import agency.android.client.organization.outcomes.Target
import agency.android.organization.outcomes.*
import org.junit.Assert.*
import org.junit.Test

class GoalModelCriteriaTest {
    @Test fun nearestAncestorIsOnlyAReferenceAndDefinitionOrderWins() {
        val result = goalsOf(goalChart(), "app")
        assertEquals(listOf("rate", "sales"), result.map { it.kpi.id })
        assertNull(result.first().own)
        assertEquals("root", result.first().above?.unit?.id)
        assertEquals("40", result.last().own?.value)
        assertEquals("product", result.last().above?.unit?.id)
        assertEquals("100", result.last().above?.target?.value)
        assertTrue(goalsOf(goalChart(), "missing").isEmpty())
    }
    @Test fun directModelCallsCannotLoopOnCyclesOrInventAChildsTarget() {
        val chart = goalChart()
        assertTrue(goalsOf(chart, "other").isEmpty())
        assertEquals(listOf("rate", "sales"), goalsOf(chart, "root").map { it.kpi.id })
        val cyclic = chart.copy(units = chart.units.map { if (it.id == "root") it.copy(parent = "app") else it })
        assertEquals(2, goalsOf(cyclic, "app").size)
        assertEquals(2, goalsOf(cyclic.copy(units = cyclic.units + cyclic.units.first()), "app").size)
    }
    @Test fun missingDaysBreakTheLineAndZeroDoesNot() {
        val series = KpiSeries(kpi("sales"), listOf(KpiPoint("2026-11-28", 2.0), KpiPoint("2026-11-30", 0.0)))
        val trend = trendOf(series, "2026-11-30", 3)
        assertEquals(listOf(2.0, null, 0.0), trend.values)
        assertEquals(listOf(listOf(0), listOf(2)), trend.runs)
        assertFalse(trend.listed)
        assertTrue(trendOf(series.copy(points = listOf(KpiPoint("2026-11-30", -1.0))), "2026-11-30", 3).listed)
        assertTrue(trend.max > 0)
    }
    @Test fun figuresRetainTheirUnitsSignsAndCurrencyDecimals() {
        assertEquals("120%", kpiValue(120.0, kpi("rate", "percent"), "en"))
        assertEquals("−2h", kpiValue(-7200.0, kpi("time", "seconds"), "en"))
        assertEquals("1.5×", kpiValue(1.5, kpi("ratio", "ratio"), "en"))
        assertEquals("1,234.57", kpiValue(1234.567, kpi("future", "future"), "en"))
        assertEquals("$12.35", kpiValue(12.345, kpi("money", "money").copy(currency = "USD"), "en"))
        assertEquals("￥123", kpiValue(123.4, kpi("yen", "money").copy(currency = "JPY"), "ja"))
        assertEquals("12.35 invalid", kpiValue(12.345, kpi("bad", "money").copy(currency = "invalid"), "en"))
        assertEquals("2026年11月30日", kpiDate("2026-11-30", "ja"))
        assertEquals("Nov 30, 2026", kpiDate("2026-11-30", "en"))
    }
}
internal fun kpi(id: String, unit: String = "count") = KpiInfo(id, id, "business", unit, "higher")
internal fun target(id: String, value: String) = Target(id, value, "2026-12-31")
internal fun goalUnit(id: String, parent: String? = null, targets: List<Target> = emptyList()) =
    ChartUnit(id, id, parent, null, null, ChartHolds(0, 0), null, null, targets)
internal fun goalChart() = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    goalUnit("root", targets = listOf(target("sales", "1000"), target("rate", "95"))),
    goalUnit("product", "root", listOf(target("sales", "100"))),
    goalUnit("app", "product", listOf(target("sales", "40"))),
    goalUnit("other"), goalUnit("child", "app", listOf(target("child", "1")))) , emptyList(),
    listOf(kpi("rate", "percent"), kpi("sales"), kpi("child")))
