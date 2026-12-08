package agency.android.client.organization

import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** The KPIs that a target names and each unit's own targets, as `docs/protocol.md` ("A unit's targets") writes them. */
class ChartTargetsTest {
    private val revenue = kpi("revenue", "Revenue", "money", "JPY")
    private val activation = kpi("activation", "Activation", "percent")

    @Test fun kpisAndTargetsAreReadInTheNodesOrderWithTheirUnits() {
        val chart = read(listOf(revenue, activation, kpi("speed", "Speed", "seconds"), kpi("odd", "Odd", "future")), mapOf(
            "product" to listOf(target("revenue", "1200000", "2027-03-31"), target("activation", "41.5", "2027-01-31")),
            "app" to listOf(target("activation", "-0.5", "2026-12-31"))))
        assertEquals(listOf("revenue", "activation", "speed", "odd"), chart.kpis.map { it.id })
        assertEquals(listOf(KpiUnit.MONEY, KpiUnit.PERCENT, KpiUnit.SECONDS, KpiUnit.UNKNOWN), chart.kpis.map { it.unit })
        assertEquals("JPY", chart.kpis.first().currency)
        assertNull(chart.kpis[1].currency)
        assertEquals(listOf(ChartTarget("revenue", "1200000", "2027-03-31"), ChartTarget("activation", "41.5", "2027-01-31")),
            chart.units.first { it.id == "product" }.targets)
        assertEquals(listOf(ChartTarget("activation", "-0.5", "2026-12-31")), chart.units.first { it.id == "app" }.targets)
        assertEquals(emptyList<ChartTarget>(), chart.units.first { it.id == "studio" }.targets)
    }

    @Test fun aChartWithNoKpisAndNoTargetsSaysNone() {
        val chart = readChart(chartBody { it })
        assertEquals(emptyList<ChartKpi>(), chart.kpis)
        assertTrue(chart.units.all { it.targets.isEmpty() })
    }

    @Test fun aValueIsDecimalTextInItsOneFormAndNothingElse() {
        for (value in listOf("0", "-3", "41.5", "123456789012345", "0.000001", "-0.5", "1000000.25")) {
            assertEquals(value, read(listOf(revenue), mapOf("app" to listOf(target("revenue", value, "2027-03-31")))).units[1].targets.single().value)
        }
        for (value in listOf("-0", "41.50", "+3", "1e3", ".5", " 41.5", "41.5 ", "01", "1234567890123456", "0.1234567", "", "NaN", "1,5", "41.")) {
            invalid(listOf(revenue), mapOf("app" to listOf(target("revenue", value, "2027-03-31"))))
        }
    }

    @Test fun aValueThatIsAJsonNumberIsRefused() {
        val body = chartBody { it + ("kpis" to JsonArray(listOf(revenue))) + ("units" to withTargets(it, "app",
            listOf(buildJsonObject { put("kpi", "revenue"); put("value", 41.5); put("by", "2027-03-31") }))) }
        assertEquals(ChartRead.Failed(Failure.INVALID_RESPONSE), ChartFixture(body = body).client.organizations().chart("acme"))
    }

    @Test fun aDeadlineIsARealCalendarDay() {
        for (by in listOf("2027-02-28", "2028-02-29", "2026-12-31")) read(listOf(revenue), mapOf("app" to listOf(target("revenue", "1", by))))
        for (by in listOf("2027-02-29", "2027-13-01", "2027-3-1", "27-03-31", "2027-03-31T00:00", "2027/03/31", "")) {
            invalid(listOf(revenue), mapOf("app" to listOf(target("revenue", "1", by))))
        }
    }

    @Test fun aTargetNamesAKpiTheChartListsAndAUnitHasOneTargetPerKpi() {
        invalid(listOf(revenue), mapOf("app" to listOf(target("activation", "1", "2027-03-31"))))
        invalid(listOf(revenue), mapOf("app" to listOf(target("revenue", "1", "2027-03-31"), target("revenue", "2", "2027-04-30"))))
        invalid(listOf(revenue, revenue), emptyMap())
        read(listOf(revenue), mapOf("app" to listOf(target("revenue", "1", "2027-03-31")), "product" to listOf(target("revenue", "2", "2027-03-31"))))
    }

    @Test fun explicitNullsAndWrongTypesAreNotInvented() {
        invalidBody(chartBody { it + ("kpis" to JsonNull) })
        invalidBody(chartBody { it + ("kpis" to JsonPrimitive("none")) })
        for (key in listOf("id", "label", "unit")) invalid(listOf(JsonObject(revenue - key)), emptyMap())
        for (key in listOf("kpi", "value", "by")) invalid(listOf(revenue), mapOf("app" to listOf(JsonObject(target("revenue", "1", "2027-03-31") - key))))
        invalidBody(chartBody { it + ("units" to JsonArray(it.getValue("units").jsonArray.map { unit ->
            JsonObject(unit.jsonObject + ("targets" to JsonNull)) })) })
    }

    private fun kpi(id: String, label: String, unit: String, currency: String? = null) = JsonObject(buildMap {
        put("id", JsonPrimitive(id)); put("label", JsonPrimitive(label)); put("kind", JsonPrimitive("business"))
        put("unit", JsonPrimitive(unit)); put("goodWhen", JsonPrimitive("higher"))
        if (currency != null) put("currency", JsonPrimitive(currency))
    })

    private fun target(kpi: String, value: String, by: String) = JsonObject(mapOf(
        "kpi" to JsonPrimitive(kpi), "value" to JsonPrimitive(value), "by" to JsonPrimitive(by)))

    private fun withTargets(root: JsonObject, unit: String, targets: List<JsonObject>) = JsonArray(root.getValue("units").jsonArray.map {
        if (it.jsonObject.getValue("id").jsonPrimitive.content == unit) JsonObject(it.jsonObject + ("targets" to JsonArray(targets))) else it
    })

    private fun body(kpis: List<JsonObject>, targets: Map<String, List<JsonObject>>) = chartBody { root ->
        val withKpis = if (kpis.isEmpty()) root else root + ("kpis" to JsonArray(kpis))
        withKpis + ("units" to JsonArray(root.getValue("units").jsonArray.map { unit ->
            val own = targets[unit.jsonObject.getValue("id").jsonPrimitive.content]
            if (own == null) unit else JsonObject(unit.jsonObject + ("targets" to JsonArray(own)))
        }))
    }

    private fun read(kpis: List<JsonObject>, targets: Map<String, List<JsonObject>>): OrganizationChart =
        (ChartFixture(body = body(kpis, targets)).client.organizations().chart("acme") as ChartRead.Ready).chart

    private fun invalid(kpis: List<JsonObject>, targets: Map<String, List<JsonObject>>) = invalidBody(body(kpis, targets))

    private fun invalidBody(body: String) =
        assertEquals(ChartRead.Failed(Failure.INVALID_RESPONSE), ChartFixture(body = body).client.organizations().chart("acme"))
}
