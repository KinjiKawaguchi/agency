package agency.android.client.organization

import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ChartTargetLimitsTest {
    @Test fun oneHundredKpisAndOneThousandTargetsAreAcceptedButNotOneMore() {
        assertEquals(100, readChart(body(100, 10)).kpis!!.size)
        assertEquals(1000, readChart(body(100, 10)).units.sumOf { it.targets!!.size })
        for (body in listOf(body(101, 1), body(100, 11))) {
            try { readChart(body); fail("limit exceeded") } catch (e: NodeFailure) { assertEquals(Failure.INVALID_RESPONSE, e.reason) }
        }
    }
    @Test fun canonicalBoundaryValuesAndMoneyCurrencyAreNotRoundedInTheReader() {
        for (value in listOf("0", "-1", "0.000001", "-999999999999999.999999")) {
            val chart = readChart(targetChart().replace("999999999999999.999999", value))
            assertEquals(value, chart.units.first().targets!!.single().value)
        }
        val money = targetChart().replace("\"unit\":\"count\"", "\"unit\":\"money\",\"currency\":\"USD\"")
        assertEquals("USD", readChart(money).kpis!!.first().currency)
        for (bad in listOf("usd", "US", "USDX")) {
            try { readChart(money.replace("USD", bad)); fail("currency") } catch (e: NodeFailure) { assertEquals(Failure.INVALID_RESPONSE, e.reason) }
        }
    }
    private fun body(kpis: Int, units: Int): String = buildJsonObject {
        put("org", "acme"); put("label", "Acme"); put("version", 1); put("shape", 2)
        put("members", JsonArray(emptyList()))
        put("kpis", JsonArray((0 until kpis).map { i -> buildJsonObject {
            put("id", "k$i"); put("label", "KPI $i"); put("kind", "business"); put("unit", "count"); put("goodWhen", "higher")
        } }))
        put("units", JsonArray((0 until units).map { i -> buildJsonObject {
            put("id", "u$i"); put("label", "Unit $i"); put("holds", buildJsonObject { put("people", 0); put("agents", 0) })
            put("targets", JsonArray((0 until kpis).map { k -> buildJsonObject {
                put("kpi", "k$k"); put("value", "0"); put("by", "2026-12-31")
            } }))
        } }))
    }.toString()
}
