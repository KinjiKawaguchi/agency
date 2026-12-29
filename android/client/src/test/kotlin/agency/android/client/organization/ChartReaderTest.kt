package agency.android.client.organization

import agency.android.client.fixture
import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test
import kotlin.random.Random

class ChartReaderTest {
    @Test fun requiredFieldsAndExplicitNullsAreNotInvented() {
        for (key in listOf("org", "label", "version", "units", "members")) {
            invalid(chartBody { it - key })
            invalid(chartBody { it + (key to JsonNull) })
        }
        for (key in listOf("shape", "head", "viewer")) invalid(chartBody { it + (key to JsonNull) })
        for (key in listOf("id", "label", "holds")) invalid(row("units") { it - key })
        for (key in listOf("parent", "head", "waiting", "team", "runtimeLead")) {
            invalid(row("units") { it + (key to JsonNull) })
        }
        for (key in listOf("id", "label", "kind", "heads")) invalid(row("members") { it - key })
        for (key in listOf("unit", "reportsTo", "role", "team")) invalid(row("members") { it + (key to JsonNull) })
    }

    @Test fun countsAreWholeNonnegativeNumbersAndVersionsArePositive() {
        for (value in listOf("-1", "0.5", "\"2\"", "true", "null", "9223372036854775808")) {
            invalid(row("units") { it + ("waiting" to Json.parseToJsonElement(value)) })
            for (key in listOf("people", "agents")) invalid(row("units") {
                it + ("holds" to JsonObject(it.getValue("holds").jsonObject + (key to Json.parseToJsonElement(value))))
            })
        }
        for (key in listOf("version", "shape")) invalid(chartBody { it + (key to JsonPrimitive(0)) })
        for (value in listOf("0", "2.0", "2e0", "9223372036854775807")) {
            val chart = readChart(row("units") { it + ("waiting" to Json.parseToJsonElement(value)) })
            assertEquals(value.toBigDecimal().longValueExact(), chart.units.first().waiting)
        }
    }

    @Test fun duplicateIdsAndUnresolvedReferencesAreRefusedWhole() {
        for (key in listOf("units", "members")) invalid(chartBody {
            it + (key to JsonArray(it.getValue(key).jsonArray + it.getValue(key).jsonArray.last()))
        })
        for (key in listOf("parent", "head")) invalid(row("units") { it + (key to JsonPrimitive("missing")) })
        for (key in listOf("unit", "reportsTo", "team")) invalid(row("members") { it + (key to JsonPrimitive("missing")) })
        invalid(row("members") { it + ("heads" to JsonArray(listOf(JsonPrimitive("missing")))) })
        invalid(row("members") { it + ("reportsTo" to it.getValue("id")) })
        invalid(row("members") { it + ("team" to JsonPrimitive("product")) })
        for (key in listOf("head", "viewer")) invalid(chartBody { it + (key to JsonPrimitive("missing")) })
        invalid(chartBody { it + ("viewer" to JsonPrimitive("app-lead")) })
        invalid(row("members", 3) { it + ("role" to JsonPrimitive("member")) })
        invalid(row("members") { it + ("kind" to JsonPrimitive("unknown")) })
        invalid(row("members") { it + ("role" to JsonPrimitive("unknown")) })
    }

    @Test fun theSeatsAreReadWhereTheNodeSaysThemAndAreNotKnownWhereItDoesNot() {
        assertEquals(listOf(ChartSeat("dan", "Dan (finance)", "studio")), readChart(fixture("org-chart-in-units")).seats)
        assertNull(readChart(chartBody { it - "seats" }).seats)
        fun with(vararg seats: String) = chartBody { it + ("seats" to Json.parseToJsonElement(seats.joinToString(",", "[", "]"))) }
        assertEquals(emptyList<ChartSeat>(), readChart(with()).seats)
        val unit = readChart(with()).units.first().id
        assertEquals(listOf(ChartSeat("eve", "Eve", unit), ChartSeat("fay", "Fay", null)),
            readChart(with("""{"id":"eve","label":"Eve","unit":"$unit"}""", """{"id":"fay","label":"Fay"}""")).seats)
        invalid(with("""{"id":"eve","label":"Eve","unit":"missing"}"""))
        invalid(with("""{"id":"eve","label":"Eve"}""", """{"id":"eve","label":"Again"}"""))
        invalid(with("""{"id":"eve"}"""))
        invalid(chartBody { it + ("seats" to JsonNull) })
    }

    @Test fun futureFieldsAreIgnoredButKnownDisplayFieldsAreMadePrintable() {
        val unsafe = "Name\n\u202eend"
        val chart = readChart(chartBody { root ->
            root + ("label" to JsonPrimitive(unsafe)) + ("future" to JsonNull) +
                ("units" to JsonArray(root.getValue("units").jsonArray.map { value ->
                    JsonObject(value.jsonObject + ("label" to JsonPrimitive(unsafe)) +
                        ("runtimeLead" to buildJsonObject { put("name", unsafe); put("party", "external") }))
                })) + ("members" to JsonArray(root.getValue("members").jsonArray.map { value ->
                    JsonObject(value.jsonObject + ("label" to JsonPrimitive(unsafe)))
                }))
        })
        assertEquals(shownLabel(unsafe), chart.label)
        assertTrue(chart.units.all { it.label == chart.label && it.runtimeLead?.name == chart.label })
        assertTrue(chart.members.all { it.label == chart.label })
        assertEquals("external", chart.units.first().runtimeLead?.party)
        assertEquals(1L, readChart(fixture("org-chart")).shape)
    }

    /** 200 seeded trees, 2..81 units: preserve order; any forward or self parent is refused. */
    @Test fun generatedParentFirstTreesPreserveOrderAndRejectEveryForwardEdge() {
        val random = Random(2232)
        repeat(200) {
            val count = random.nextInt(2, 82)
            val units = (0 until count).map { index -> buildJsonObject {
                put("id", "unit-$index"); put("label", "Unit $index")
                if (index > 0) put("parent", "unit-${random.nextInt(index)}")
                put("holds", buildJsonObject { put("people", 0); put("agents", 0) })
            } }
            val root = buildJsonObject {
                put("org", "acme"); put("label", "Acme"); put("version", 1); put("shape", 2)
                put("units", JsonArray(units)); put("members", JsonArray(emptyList()))
            }
            assertEquals(units.map { it.getValue("id").jsonPrimitive.content }, readChart(root.toString()).units.map { it.id })
            val index = random.nextInt(count)
            val forward = random.nextInt(index, count)
            val broken = units.mapIndexed { i, unit ->
                if (i == index) JsonObject(unit + ("parent" to JsonPrimitive("unit-$forward"))) else unit
            }
            invalid(JsonObject(root + ("units" to JsonArray(broken))).toString())
        }
    }

    private fun invalid(body: String) {
        val result = ChartFixture(body = body).client.organizations().chart("acme")
        assertEquals(ChartRead.Failed(Failure.INVALID_RESPONSE), result)
    }

    private fun row(key: String, index: Int = 0, change: (JsonObject) -> Map<String, JsonElement>) = chartBody { root ->
        root + (key to JsonArray(root.getValue(key).jsonArray.mapIndexed { i, value ->
            if (i == index) JsonObject(change(value.jsonObject)) else value
        }))
    }
}
