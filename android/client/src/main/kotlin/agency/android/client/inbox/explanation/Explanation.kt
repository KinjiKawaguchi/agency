package agency.android.client.inbox.explanation

/** Read-only presentation data. All text belongs to the author, never to application controls. */
data class Explanation(val summary: String, val background: Background, val parts: List<Part>, val page: RequestPage? = null) {
    val hasContent: Boolean get() = summary.isNotBlank() || background.hasContent || parts.isNotEmpty() || page != null
}

data class Background(val about: String, val whyNow: String, val ifNobodyDecides: String, val terms: List<Term>) {
    val hasContent: Boolean get() = listOf(about, whyNow, ifNobodyDecides).any(String::isNotBlank) || terms.isNotEmpty()
}
data class Term(val term: String, val meaning: String)
data class DeltaRow(val label: String, val from: String, val to: String, val effect: String?)
data class CheckItem(val text: String, val done: Boolean)
data class BarItem(val label: String, val value: ULong)

/** How a plugin's panel asks a text or a cell to be drawn: two words the node checks, never a colour. An explanation of a request has none. */
enum class Tone { GOOD, WARN }

/** The tone of one cell of a table's body: `row` counts the rows from 0, `column` the columns from 0; the header is never toned. */
data class CellTone(val row: Int, val column: Int, val tone: Tone)

sealed interface Part {
    data class Text(val title: String?, val text: String, val tone: Tone? = null) : Part
    data class Delta(val title: String?, val rows: List<DeltaRow>) : Part
    data class Table(val title: String?, val columns: List<String>, val rows: List<List<String>>, val recommended: Int?, val tones: List<CellTone> = emptyList()) : Part
    data class Bars(val title: String?, val items: List<BarItem>, val decimals: Int, val max: ULong?, val unit: String?) : Part {
        fun number(item: BarItem): String {
            if (decimals == 0) return item.value.toString()
            val digits = item.value.toString().padStart(decimals + 1, '0')
            return digits.dropLast(decimals) + "." + digits.takeLast(decimals)
        }
        fun fill(item: BarItem): Float {
            val maximum = max ?: items.maxOfOrNull { it.value } ?: return 0f
            return if (maximum == 0uL) 0f else (item.value.toDouble() / maximum.toDouble()).coerceIn(0.0, 1.0).toFloat()
        }
    }
    data class Checklist(val title: String?, val items: List<CheckItem>) : Part
    data class Caution(val text: String) : Part
    data class Source(val text: String) : Part
    data class Mock(val title: String, val html: String, val fallback: String) : Part
}

/** Adjacent small parts share a row; every other part retains its place in the author's order. */
fun Explanation.partRows(wide: Boolean): List<List<Part>> {
    fun small(part: Part) = part is Part.Delta || part is Part.Bars || part is Part.Checklist
    return parts.fold(emptyList()) { rows, part ->
        val last = rows.lastOrNull()
        if (wide && small(part) && last?.size == 1 && small(last.single())) rows.dropLast(1) + listOf(last + part)
        else rows + listOf(listOf(part))
    }
}

/** Only accepted, visible author text participates in search, including content absent from context. */
fun Explanation.searchTexts(): List<String> = listOf(summary, background.about, background.whyNow,
    background.ifNobodyDecides) + background.terms.flatMap { listOf(it.term, it.meaning) } + listOfNotNull(page?.fallback) + parts.flatMap { part ->
    when (part) {
        is Part.Text -> listOfNotNull(part.title, part.text)
        is Part.Delta -> listOfNotNull(part.title) + part.rows.flatMap { listOf(it.label, it.from, it.to) }
        is Part.Table -> listOfNotNull(part.title) + part.columns + part.rows.flatten()
        is Part.Bars -> listOfNotNull(part.title) + part.items.flatMap { listOf(it.label, part.number(it) + part.unit.orEmpty()) }
        is Part.Checklist -> listOfNotNull(part.title) + part.items.map { it.text }
        is Part.Caution -> listOf(part.text)
        is Part.Source -> listOf(part.text)
        is Part.Mock -> listOf(part.title, part.fallback)
    }
}
