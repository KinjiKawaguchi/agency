package agency.android.organization.goal

import agency.android.organization.outcomes.kpiAxis
import org.junit.Assert.assertEquals
import org.junit.Test

class KpiAxisCriteriaTest {
    @Test fun compactTicksKeepCurrencyAndLocaleWithoutChangingTheFullFigure() {
        assertEquals("1.2K", kpiAxis(1200.0, kpi("count"), "en"))
        assertEquals("1.2万", kpiAxis(12000.0, kpi("count"), "ja"))
        assertEquals("$1.2K", kpiAxis(1200.0, kpi("money", "money").copy(currency = "USD"), "en"))
        assertEquals("120%", kpiAxis(120.0, kpi("rate", "percent"), "en"))
    }
}
