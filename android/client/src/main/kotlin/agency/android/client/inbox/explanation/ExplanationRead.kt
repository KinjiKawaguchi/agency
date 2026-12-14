package agency.android.client.inbox.explanation

import agency.android.client.text.hiddenIn
import agency.android.client.text.isNodeWhitespace
import kotlinx.serialization.json.*

/** A malformed optional explanation must not make a request, or its team's inbox, unreadable. */
fun readExplanation(raw: JsonElement?, context: String): Explanation? = try {
    if (raw == null || raw is JsonNull) null else {
        val root = raw.jsonObject
        val parts = root.array("parts", 20)
        require(parts.count { it.jsonObject["type"] == JsonPrimitive("mock") } <= 2)
        val encoded = withoutPageTexts(root, parts).toString()
        require(encoded.codePointCount(0, encoded.length) <= 30_000)
        val summary = root.text("summary", 300)
        require(context.trimStart(::isNodeWhitespace).startsWith(summary.trimStart(::isNodeWhitespace)))
        Explanation(summary, readBackground(root.getValue("background").jsonObject),
            parts.mapNotNull { readPart(it.jsonObject) }, readPage(root)).takeIf { it.hasContent }
    }
} catch (_: IllegalArgumentException) { null }
catch (_: NoSuchElementException) { null }

/** Only the pages of mocks and the request's page are outside the whole limit; titles, fallbacks and all other data still count. */
private fun withoutPageTexts(root: JsonObject, parts: JsonArray): JsonObject {
    val withoutMockPages = JsonObject(root + ("parts" to JsonArray(parts.map { element ->
        val part = element.jsonObject
        if (part["type"] == JsonPrimitive("mock")) JsonObject(part + ("html" to JsonPrimitive(""))) else part
    })))
    val page = (root["page"] as? JsonObject) ?: return withoutMockPages
    return JsonObject(withoutMockPages + ("page" to JsonObject(page + ("html" to JsonPrimitive("")))))
}

private fun readBackground(raw: JsonObject): Background = Background(
    raw.text("about", 1000, true), raw.text("whyNow", 1000, true), raw.text("ifNobodyDecides", 1000, true),
    raw.optional("terms")?.let { raw.array("terms", 20).map { entry ->
        val term = entry.jsonObject
        Term(term.text("term", 80), term.text("meaning", 300))
    }.filter { it.term.isNotBlank() && it.meaning.isNotBlank() } }.orEmpty(),
)

/**
 * The parts of a plugin's panel, which are read as the parts of an explanation are, with the tones of a text and of the cells of a table and without `mock`: at most
 * 20, the whole at most 30,000 characters, a part of a type this client does not know left out. `null` when anything else does not parse (the node would not have sent
 * it), so that the panel says it cannot be read and nothing of it is drawn.
 */
fun readPluginParts(raw: JsonElement?): List<Part>? = try {
    val parts = if (raw == null || raw is JsonNull) JsonArray(emptyList()) else raw.jsonArray
    require(parts.size <= 20 && parts.toString().let { it.codePointCount(0, it.length) } <= 30_000)
    require(parts.none { it.jsonObject["type"] == JsonPrimitive("mock") })
    parts.mapNotNull { readPart(it.jsonObject, plugin = true) }
} catch (_: IllegalArgumentException) { null }
catch (_: NoSuchElementException) { null }

private fun readPart(raw: JsonObject, plugin: Boolean = false): Part? {
    val type = raw.text("type", 30_000)
    if (type in setOf("text", "delta", "table", "bars", "checklist")) raw.title()
    return when (type) {
        "text" -> raw.text("text", 2000, true).takeIf(String::isNotBlank)?.let { Part.Text(raw.title(), it, if (plugin) raw.tone() else null) }
        "delta" -> readDelta(raw)
        "table" -> readTable(raw, plugin)
        "bars" -> readBars(raw)
        "checklist" -> readChecklist(raw)
        "caution" -> raw.text("text", 1000, true).takeIf(String::isNotBlank)?.let { Part.Caution(it) }
        "source" -> raw.text("text", 300).takeIf(String::isNotBlank)?.let { Part.Source(it) }
        "mock" -> readMock(raw)
        else -> null
    }
}

private fun readMock(raw: JsonObject): Part.Mock {
    val title = raw.text("title", 100)
    val html = raw.getValue("html").checkedText(60_000, lines = true, tabs = true)
    val fallback = raw.text("fallback", 1000, true)
    require(listOf(title, html, fallback).none { it.trim(::isNodeWhitespace).isEmpty() })
    return Part.Mock(title, html, fallback)
}

private fun readDelta(raw: JsonObject): Part? {
    val rows = raw.array("rows", 12).map { element ->
        val row = element.jsonObject
        DeltaRow(row.text("label", 100), row.text("from", 60), row.text("to", 60),
            row.optionalText("effect", 30_000)?.takeIf { it in setOf("better", "worse") })
    }
    val visible = rows.filter { listOf(it.label, it.from, it.to).any(String::isNotBlank) }
    return visible.takeIf(List<DeltaRow>::isNotEmpty)?.let { Part.Delta(raw.title(), it) }
}

private fun readTable(raw: JsonObject, plugin: Boolean): Part? {
    val columns = raw.array("columns", 6).map { it.checkedText(120) }
    require(columns.isNotEmpty())
    val rows = raw.array("rows", 30).map { element ->
        element.jsonArray.also { require(it.size == columns.size) }.map { it.checkedText(120) }
    }
    val recommended = raw.optional("recommended")?.count()?.also { require(it > 0uL && it < columns.size.toULong()) }?.toInt()
    val tones = if (plugin) raw.cellTones(rows.size, columns.size) else emptyList()
    val kept = rows.withIndex().filter { (_, row) -> row.any(String::isNotBlank) }
    // A tone is of a cell of the row as the author wrote it: it follows the row when blank rows are left out.
    val shown = kept.map { it.value }
    val moved = tones.mapNotNull { tone -> kept.indexOfFirst { it.index == tone.row }.takeIf { it >= 0 }?.let { tone.copy(row = it) } }
    return shown.takeIf(List<List<String>>::isNotEmpty)?.let { Part.Table(raw.title(), columns, it, recommended, moved) }
}

private fun JsonObject.tone(): Tone? = optional("tone")?.let { toneOf(it.checkedText(10)) }

private fun toneOf(word: String): Tone = when (word) {
    "good" -> Tone.GOOD
    "warn" -> Tone.WARN
    else -> throw IllegalArgumentException("a tone is good or warn")
}

/** The tones of the cells of a table's body; each cell has at most one, and a cell must be one of the table. */
private fun JsonObject.cellTones(rows: Int, columns: Int): List<CellTone> {
    val tones = optional("tones")?.jsonArray.orEmpty().map { element ->
        val one = element.jsonObject
        // Compared as numbers of the wire's own size before they are made small: a row of 4294967296 is not row 0.
        val row = one.getValue("row").count()
        val column = one.getValue("column").count()
        require(row < rows.toULong() && column < columns.toULong())
        CellTone(row.toInt(), column.toInt(), toneOf(one.getValue("tone").checkedText(10)))
    }
    require(tones.map { it.row to it.column }.distinct().size == tones.size)
    return tones
}

private fun readBars(raw: JsonObject): Part? {
    val items = raw.array("items", 20).map { element ->
        val item = element.jsonObject
        BarItem(item.text("label", 60), item.getValue("value").count())
    }
    val decimals = raw.optional("decimals")?.count()?.also { require(it <= 3uL) }?.toInt() ?: 0
    val max = raw.optional("max")?.count()?.also { require(it > 0uL) }
    val unit = raw.optionalText("unit", 12)
    return items.takeIf(List<BarItem>::isNotEmpty)?.let { Part.Bars(raw.title(), it, decimals, max, unit) }
}

private fun readChecklist(raw: JsonObject): Part? {
    val items = raw.array("items", 30).map { element ->
        val item = element.jsonObject
        val done = item.getValue("done").jsonPrimitive
        require(!done.isString)
        CheckItem(item.text("text", 200), requireNotNull(done.booleanOrNull))
    }
    return items.filter { it.text.isNotBlank() }.takeIf(List<CheckItem>::isNotEmpty)?.let { Part.Checklist(raw.title(), it) }
}

private fun JsonObject.array(name: String, maximum: Int): JsonArray =
    getValue(name).jsonArray.also { require(it.size <= maximum) }

private fun JsonObject.optional(name: String): JsonElement? = get(name)?.takeUnless { it is JsonNull }
private fun JsonObject.title(): String? = optionalText("title", 100)?.takeIf(String::isNotBlank)
private fun JsonObject.optionalText(name: String, maximum: Int): String? = optional(name)?.checkedText(maximum)
private fun JsonObject.text(name: String, maximum: Int, lines: Boolean = false): String = getValue(name).checkedText(maximum, lines)

internal fun JsonElement.checkedText(maximum: Int, lines: Boolean = false, tabs: Boolean = false, returns: Boolean = false): String {
    val value = jsonPrimitive
    require(value.isString)
    return value.content.also { text ->
        require(text.codePointCount(0, text.length) <= maximum)
        val codes = text.codePoints().toArray()
        val hidden = hiddenIn(codes)
        require(codes.indices.all { (lines && codes[it] == 10) || (tabs && codes[it] == 9) || (returns && codes[it] == 13) ||
            (!hidden[it] && codes[it] !in 0xD800..0xDFFF) })
    }
}

private fun JsonElement.count(): ULong {
    val value = jsonPrimitive
    require(!value.isString && value.content.matches(Regex("[0-9]+")))
    return requireNotNull(value.content.toULongOrNull())
}
