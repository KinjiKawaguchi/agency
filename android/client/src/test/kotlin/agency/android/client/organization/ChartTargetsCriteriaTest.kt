package agency.android.client.organization

import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ChartTargetsCriteriaTest {
    @Test fun definitionsAndCanonicalTargetsKeepTheirOrderAndPrecision() {
        val chart = readChart(targetChart())
        assertEquals(listOf("sales", "ratio"), chart.kpis?.map { it.id })
        assertEquals("999999999999999.999999", chart.units.first().targets?.first()?.value)
        assertEquals("2028-02-29", chart.units.first().targets?.first()?.by)
        assertNull(readChart(chartBody { it - "kpis" }).kpis)
        assertNull(readChart(chartBody { it }).units.first().targets)
    }
    @Test fun malformedDecimalCalendarOrDefinitionRefusesTheWholeChart() {
        for (bad in listOf("-0", "01", "1.0", "1e2", "+1", "1000000000000000", "0.0000001", "NaN"))
            invalid(targetChart().replace("999999999999999.999999", bad))
        for (bad in listOf("2027-02-29", "2028-2-29", "2028-02-30", "2028-02-29Z"))
            invalid(targetChart().replace("2028-02-29", bad))
        invalid(targetChart().replace("\"kpi\":\"sales\"", "\"kpi\":\"missing\""))
        invalid(targetChart().replace("\"unit\":\"count\"", "\"unit\":\"future\""))
        invalid(targetChart().replace("\"goodWhen\":\"higher\"", "\"goodWhen\":\"future\""))
        invalid(targetChart().replace("\"kind\":\"business\"", "\"kind\":\"future\""))
        invalid(targetChart().replace("\"unit\":\"count\"", "\"unit\":\"money\""))
        invalid(targetChart().replace("\"id\":\"ratio\"", "\"id\":\"sales\""))
    }
    @Test fun duplicateTargetsAndLimitsAreNotSilentlyDropped() {
        val target = Json.parseToJsonElement(targetChart()).jsonObject
        val units = target.getValue("units").jsonArray
        val first = units.first().jsonObject
        val targets = first.getValue("targets").jsonArray
        invalid(JsonObject(target + ("units" to JsonArray(listOf(JsonObject(first + ("targets" to JsonArray(targets + targets)))) + units.drop(1)))).toString())
        val definitions = target.getValue("kpis").jsonArray.first().jsonObject
        invalid(JsonObject(target + ("kpis" to JsonArray((0..100).map { JsonObject(definitions + ("id" to JsonPrimitive("k$it"))) }))).toString())
    }
    private fun invalid(body: String) {
        try { readChart(body); fail("Accepted malformed targets") }
        catch (failure: NodeFailure) { assertEquals(Failure.INVALID_RESPONSE, failure.reason) }
    }
}
internal fun targetChart(): String = chartBody { raw ->
    val definitions = """[{"id":"sales","label":"Sales","kind":"business","unit":"count","goodWhen":"higher"},{"id":"ratio","label":"Ratio","kind":"product","unit":"ratio","goodWhen":"lower"}]"""
    raw + ("kpis" to Json.parseToJsonElement(definitions)) + ("units" to JsonArray(raw.getValue("units").jsonArray.mapIndexed { i, unit ->
        if (i != 0) unit else JsonObject(unit.jsonObject + ("targets" to Json.parseToJsonElement("""[{"kpi":"sales","value":"999999999999999.999999","by":"2028-02-29"}]""")))
    }))
}
