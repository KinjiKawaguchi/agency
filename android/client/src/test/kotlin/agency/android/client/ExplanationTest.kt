package agency.android.client

import agency.android.client.inbox.*
import agency.android.client.inbox.explanation.*
import agency.android.client.node.*
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ExplanationTest {
    private val sample = wireJson.parseToJsonElement(File(System.getProperty("agency.fixtures"),
        "../request-explanation.sample.json").readText()).jsonObject
    private val context = sample.getValue("context").jsonPrimitive.content
    private val raw = sample.getValue("explanation").jsonObject
    private fun read(value: JsonElement = raw) = readExplanation(value, context)
    private fun changedPart(index: Int, change: (JsonObject) -> JsonObject): JsonObject {
        val parts = raw.getValue("parts").jsonArray.mapIndexed { at, part -> if (at == index) change(part.jsonObject) else part }
        return JsonObject(raw + ("parts" to JsonArray(parts)))
    }

    @Test fun sharedCatalogRetainsOrderValuesAndAuthorsClaims() {
        val explanation = read()!!
        assertEquals(7, explanation.parts.size)
        assertEquals("forecast", explanation.background.terms.single().term)
        val delta = explanation.parts[1] as Part.Delta
        assertEquals(listOf("better", "worse", null), delta.rows.map { it.effect })
        val table = explanation.parts[2] as Part.Table
        assertEquals("", table.columns.first()); assertEquals(1, table.recommended)
        val bars = explanation.parts[3] as Part.Bars
        assertEquals("61.2", bars.number(bars.items.first()))
        assertEquals(0.612f, bars.fill(bars.items.first()), 0.0001f)
        assertTrue(explanation.parts[5] is Part.Caution)
        assertTrue(explanation.parts.last() is Part.Source)
        assertEquals(listOf(1, 1, 1, 2, 1, 1), explanation.partRows(true).map { it.size })
        assertTrue(explanation.partRows(false).all { it.size == 1 })
    }

    @Test fun unknownPartAndEffectKeepTheRemainingExplanation() {
        val parts = raw.getValue("parts").jsonArray
        val extended = JsonObject(raw + ("parts" to JsonArray(parts + buildJsonObject { put("type", "future") })))
        assertEquals(read(), read(extended))
        val changed = changedPart(1) { part -> JsonObject(part + ("rows" to JsonArray(
            part.getValue("rows").jsonArray.map { row -> JsonObject(row.jsonObject + ("effect" to JsonPrimitive("future"))) }))) }
        assertTrue((read(changed)!!.parts[1] as Part.Delta).rows.all { it.effect == null })
    }

    @Test fun malformedKnownPartsAndOversizedOrHiddenContentFallBackToContext() {
        val invalid = listOf(JsonPrimitive("bad"), JsonObject(raw - "background"),
            JsonObject(raw + ("summary" to JsonPrimitive("wrong summary"))),
            JsonObject(raw + ("summary" to JsonPrimitive("x".repeat(301)))),
            changedPart(0) { JsonObject(it - "text") },
            changedPart(0) { JsonObject(it + ("text" to JsonPrimitive("x\u202Ehidden"))) },
            changedPart(0) { JsonObject(it + ("title" to JsonPrimitive("not\na line"))) },
            changedPart(2) { JsonObject(it + ("recommended" to JsonPrimitive(0))) },
            changedPart(2) { JsonObject(it + ("rows" to buildJsonArray { add(buildJsonArray { add("short") }) })) },
            changedPart(3) { JsonObject(it + ("decimals" to JsonPrimitive(4))) },
            changedPart(3) { JsonObject(it + ("max" to JsonPrimitive(0))) },
            JsonObject(raw + ("parts" to JsonArray(List(21) { raw.getValue("parts").jsonArray[0] }))),
            JsonObject(raw + ("extra" to JsonPrimitive("x".repeat(30_001)))))
        invalid.forEach { assertNull(it.toString().take(100), read(it)) }
    }

    @Test fun emptyContentHasNoPartsOrHeadingsButStillValidatesKnownMembers() {
        val empty = wireJson.parseToJsonElement("""{
            "summary":"", "background":{"about":"","whyNow":"","ifNobodyDecides":"","terms":[]},
            "parts":[{"type":"text","title":"Empty title","text":""},
            {"type":"delta","title":"No changes","rows":[{"label":"","from":"","to":""}]},
            {"type":"table","title":"Empty table","columns":["","Option"],"rows":[["",""]]},
            {"type":"checklist","title":"Empty checklist","items":[{"text":"","done":false}]}]}
        """)
        assertNull(readExplanation(empty, "Plain context"))
        val malformed = changedPart(0) { JsonObject(it + mapOf("text" to JsonPrimitive(""), "title" to JsonPrimitive("bad\nline"))) }
        assertNull(read(malformed))
    }

    @Test fun barsKeepUnsignedIntegerPrecisionAndClampOnlyTheirDrawnLength() {
        fun bars(value: String, decimals: Int = 3, maximum: String = "1000"): Part.Bars? {
            val part = wireJson.parseToJsonElement("""{"type":"bars","items":[{"label":"n","value":$value}],"decimals":$decimals,"max":$maximum}""")
            val explanation = JsonObject(raw + ("parts" to buildJsonArray { add(part) }))
            return read(explanation)?.parts?.single() as? Part.Bars
        }
        val largest = bars("18446744073709551615")!!
        assertEquals("18446744073709551.615", largest.number(largest.items.single()))
        assertEquals(1f, largest.fill(largest.items.single()), 0f)
        val zero = bars("0")!!
        assertEquals("0.000", zero.number(zero.items.single())); assertEquals(0f, zero.fill(zero.items.single()), 0f)
        listOf("1.5", "1e2", "-1", "\"12\"", "18446744073709551616").forEach { assertNull(bars(it)) }
    }

    @Test fun capabilityControlsExplanationWhileMalformedOptionalDataKeepsTheRequest() {
        val base = wireJson.parseToJsonElement(fixture("team-snapshot-local")).jsonObject
        val view = base.getValue("view").jsonObject
        val request = view.getValue("requests").jsonArray.first().jsonObject
        fun client(capabilities: String, explanation: JsonElement): NodeClient {
            val rich = JsonObject(request + mapOf("context" to JsonPrimitive(context), "explanation" to explanation))
            val snapshot = JsonObject(base + ("view" to JsonObject(view + ("requests" to JsonArray(
                listOf(rich) + view.getValue("requests").jsonArray.drop(1))))))
            return NodeClient(NodeTransport { path, _, _ -> NodeResponse(200, when (path) {
                "/api/about" -> about.replace("deviceCustody", capabilities)
                "/api/me" -> fixture("me")
                else -> snapshot.toString()
            }) }, release)
        }
        assertNull(client("deviceCustody", raw).inbox().requests.first().request.explanation)
        assertEquals(raw, client("richRequests", raw).inbox().requests.first().request.explanation)
        val malformed = client("richRequests", JsonPrimitive(42)).inbox().requests.first().request
        assertEquals(context, malformed.context)
        assertNull(readExplanation(malformed.explanation, malformed.context))
    }
}
