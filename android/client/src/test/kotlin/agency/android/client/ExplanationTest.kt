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

    @Test fun aRequestsExplanationTakesNoToneOfATextOrOfATableCell() {
        val parts = raw.getValue("parts").jsonArray.map { part ->
            when (part.jsonObject["type"]?.jsonPrimitive?.content) {
                "text" -> part.jsonObject.with("tone", JsonPrimitive("warn"))
                "table" -> part.jsonObject.with("tones", JsonArray(listOf(buildJsonObject { put("row", 0); put("column", 0); put("tone", "warn") })))
                else -> part
            }
        }
        val explanation = read(JsonObject(raw + ("parts" to JsonArray(parts))))!!
        val texts = explanation.parts.filterIsInstance<Part.Text>()
        val tables = explanation.parts.filterIsInstance<Part.Table>()
        assertTrue(texts.isNotEmpty() && tables.isNotEmpty())
        assertTrue(texts.all { it.tone == null })
        assertTrue(tables.all { it.tones.isEmpty() })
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
                "/api/decisions?limit=20" -> fixture("decision-log")
                else -> snapshot.toString()
            }) }, release)
        }
        assertNull(client("deviceCustody", raw).inbox().requests.first().request.explanation)
        assertEquals(raw, client("richRequests", raw).inbox().requests.first().request.explanation)
        val malformed = client("richRequests", JsonPrimitive(42)).inbox().requests.first().request
        assertEquals(context, malformed.context)
        assertNull(readExplanation(malformed.explanation, malformed.context))
    }

    // The limits are the node's (`agency_proto::explanation::limits`): at the limit the part is read, one over it the
    // whole explanation is left out, and the request shows its context.
    private fun JsonObject.with(name: String, value: JsonElement) = JsonObject(this + (name to value))
    private fun text(length: Int, unit: String = "a") = JsonPrimitive(unit.repeat(length))
    private fun background(change: (JsonObject) -> JsonObject) = JsonObject(raw + ("background" to change(raw.getValue("background").jsonObject)))
    private fun part(index: Int, name: String, value: JsonElement) = changedPart(index) { it.with(name, value) }
    private fun cells(count: Int, text: String = "x") = JsonArray(List(count) { JsonPrimitive(text) })
    private fun items(count: Int, item: JsonObject) = JsonArray(List(count) { item })

    @Test fun everyLimitOfTheNodeHoldsAtItsEdge() {
        val kinds = raw.getValue("parts").jsonArray.map { it.jsonObject.getValue("type").jsonPrimitive.content }
        assertEquals(listOf("text", "delta", "table", "bars", "checklist", "caution", "source"), kinds)
        val term = { length: Int, meaning: Int -> buildJsonObject { put("term", "t".repeat(length)); put("meaning", "m".repeat(meaning)) } }
        val row = { label: Int, from: Int, to: Int -> buildJsonObject {
            put("label", "l".repeat(label)); put("from", "f".repeat(from)); put("to", "t".repeat(to)) } }
        val width = raw.getValue("parts").jsonArray[2].jsonObject.getValue("columns").jsonArray.size
        val limits: List<Pair<String, Pair<Int, (Int) -> JsonObject>>> = listOf(
            "about" to (1000 to { n -> background { it.with("about", text(n)) } }),
            "whyNow" to (1000 to { n -> background { it.with("whyNow", text(n)) } }),
            "ifNobodyDecides" to (1000 to { n -> background { it.with("ifNobodyDecides", text(n)) } }),
            "terms" to (20 to { n -> background { it.with("terms", items(n, term(1, 1))) } }),
            "term" to (80 to { n -> background { it.with("terms", items(1, term(n, 1))) } }),
            "meaning" to (300 to { n -> background { it.with("terms", items(1, term(1, n))) } }),
            "parts" to (20 to { n -> JsonObject(raw + ("parts" to items(n, buildJsonObject { put("type", "caution"); put("text", "c") }))) }),
            "title" to (100 to { n -> part(0, "title", text(n)) }),
            "text" to (2000 to { n -> part(0, "text", text(n)) }),
            "caution" to (1000 to { n -> part(5, "text", text(n)) }),
            "source" to (300 to { n -> part(6, "text", text(n)) }),
            "delta rows" to (12 to { n -> part(1, "rows", items(n, row(1, 1, 1))) }),
            "delta label" to (100 to { n -> part(1, "rows", items(1, row(n, 1, 1))) }),
            "delta from" to (60 to { n -> part(1, "rows", items(1, row(1, n, 1))) }),
            "delta to" to (60 to { n -> part(1, "rows", items(1, row(1, 1, n))) }),
            "table columns" to (6 to { n -> changedPart(2) { it.with("columns", cells(n)).with("rows", JsonArray(listOf(cells(n)))).with("recommended", JsonPrimitive(1)) } }),
            "table rows" to (30 to { n -> part(2, "rows", JsonArray(List(n) { cells(width) })) }),
            "table header cell" to (120 to { n -> part(2, "columns", JsonArray(listOf(JsonPrimitive("n".repeat(n))) + cells(width - 1))) }),
            "table cell" to (120 to { n -> part(2, "rows", JsonArray(listOf(JsonArray(listOf(JsonPrimitive("c".repeat(n))) + cells(width - 1))))) }),
            "bars items" to (20 to { n -> part(3, "items", items(n, buildJsonObject { put("label", "b"); put("value", 1) })) }),
            "bars label" to (60 to { n -> part(3, "items", items(1, buildJsonObject { put("label", "b".repeat(n)); put("value", 1) })) }),
            "bars unit" to (12 to { n -> part(3, "unit", text(n)) }),
            "checklist items" to (30 to { n -> part(4, "items", items(n, buildJsonObject { put("text", "c"); put("done", false) })) }),
            "checklist text" to (200 to { n -> part(4, "items", items(1, buildJsonObject { put("text", "c".repeat(n)); put("done", false) })) }),
        )
        for ((name, limit) in limits) {
            val (edge, build) = limit
            assertNotNull("$name at $edge", read(build(edge)))
            assertNull("$name at ${edge + 1}", read(build(edge + 1)))
        }
    }

    @Test fun theSummaryAndTheWholeAreCountedInCodePoints() {
        val emoji = "\uD83D\uDE00"
        for (unit in listOf("a", emoji)) {
            val at = JsonObject(raw + ("summary" to text(300, unit)))
            assertNotNull(unit, readExplanation(at, unit.repeat(300)))
            val over = JsonObject(raw + ("summary" to text(301, unit)))
            assertNull(unit, readExplanation(over, unit.repeat(301)))
        }
        // The whole JSON admits 30,000 code points, with each text part within its own limit.
        fun whole(extra: Int, unit: String): JsonObject {
            val empty = JsonObject(raw + mapOf("background" to buildJsonObject { put("about", ""); put("whyNow", ""); put("ifNobodyDecides", "") }))
            fun with(count: Int, last: Int) = JsonObject(empty + ("parts" to JsonArray(List(count) { buildJsonObject {
                put("type", "text"); put("text", unit.repeat(2000)) } } + buildJsonObject { put("type", "text"); put("text", unit.repeat(last)) })))
            fun size(count: Int) = with(count, 0).toString().let { it.codePointCount(0, it.length) }
            val count = (1..19).first { 30_000 - size(it) <= 2000 }
            return with(count, 30_000 - size(count) + extra)
        }
        for (unit in listOf("a", emoji)) {
            val at = whole(0, unit)
            val encoded = at.toString()
            assertEquals(30_000, encoded.codePointCount(0, encoded.length))
            assertNotNull(unit, read(at))
            assertNull(unit, read(whole(1, unit)))
        }
    }

    @Test fun theNodesWhitespaceSetDecidesWhereTheContextBeginsWithTheSummary() {
        val summary = raw.getValue("summary").jsonPrimitive.content
        for (char in "\u0085\u00A0\u2007\u3000\t\n") assertNotNull("U+%04X".format(char.code), readExplanation(raw, "$char$summary\nmore"))
        for (char in '\u001C'..'\u001F') assertNull("U+%04X".format(char.code), readExplanation(raw, "$char$summary\nmore"))
        val spaced = JsonObject(raw + ("summary" to JsonPrimitive("\u3000$summary")))
        assertNotNull(readExplanation(spaced, summary))
        assertNull(readExplanation(raw, summary.drop(1)))
    }

    @Test fun valuesOfTheWrongTypeAreMalformedAndBlankTermsAreNotShown() {
        val width = raw.getValue("parts").jsonArray[2].jsonObject.getValue("columns").jsonArray.size
        val row = { effect: JsonElement -> buildJsonObject { put("label", "l"); put("from", "f"); put("to", "t"); put("effect", effect) } }
        val malformed = listOf(
            part(1, "rows", items(1, row(JsonPrimitive(5)))),
            part(4, "items", items(1, buildJsonObject { put("text", "c"); put("done", "true") })),
            part(4, "items", items(1, buildJsonObject { put("text", "c"); put("done", 1) })),
            part(2, "recommended", JsonPrimitive(width)),
            changedPart(2) { it.with("columns", JsonArray(emptyList())).with("rows", JsonArray(emptyList())).with("recommended", JsonNull) },
        )
        malformed.forEach { assertNull(it.toString().take(80), read(it)) }
        assertNotNull(read(part(1, "rows", items(1, row(JsonNull)))))
        val terms = JsonArray(listOf(buildJsonObject { put("term", ""); put("meaning", "m") }, buildJsonObject { put("term", "t"); put("meaning", "m") }))
        assertEquals(listOf(Term("t", "m")), read(background { it.with("terms", terms) })!!.background.terms)
        val whole = JsonObject(raw + ("parts" to buildJsonArray { add(wireJson.parseToJsonElement(
            """{"type":"bars","items":[{"label":"n","value":18446744073709551615}]}""")) }))
        val bars = read(whole)!!.parts.single() as Part.Bars
        assertEquals("18446744073709551615", bars.number(bars.items.single()))
    }
}
