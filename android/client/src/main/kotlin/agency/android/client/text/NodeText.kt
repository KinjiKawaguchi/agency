package agency.android.client.text

// Shared by input validation and display; pinned by testdata/label-hidden-chars.json.
// A tag character (U+E0020..U+E007F) is hidden on its own. A text is judged with [hiddenIn] and [hasHidden], which pass over the three
// subdivision flags that Unicode recommends (England, Scotland, Wales) whole, each as its exact sequence (`keptSequences` of the shared file).
internal fun isHidden(code: Int): Boolean = when (code) {
    in 0x0000..0x001F, in 0x007F..0x009F, 0x00AD, 0x061C, 0x180E, 0x200B,
    in 0x200E..0x200F, in 0x2028..0x2029, in 0x202A..0x202E, in 0x2060..0x206F,
    0xFEFF, in 0xFFF9..0xFFFB, 0xE0001, in 0xE0020..0xE007F -> true
    else -> false
}

// A black flag (U+1F3F4), the tag letters of England (gbeng), Scotland (gbsct) or Wales (gbwls), and the cancel tag (U+E007F). Any other
// tag character is hidden: a general rule for tag sequences would let a text carry words after any base emoji.
private val keptFlags: List<IntArray> = listOf(
    intArrayOf(0x1F3F4, 0xE0067, 0xE0062, 0xE0065, 0xE006E, 0xE0067, 0xE007F),
    intArrayOf(0x1F3F4, 0xE0067, 0xE0062, 0xE0073, 0xE0063, 0xE0074, 0xE007F),
    intArrayOf(0x1F3F4, 0xE0067, 0xE0062, 0xE0077, 0xE006C, 0xE0073, 0xE007F),
)

private fun startsWith(codes: IntArray, at: Int, flag: IntArray): Boolean =
    at + flag.size <= codes.size && flag.indices.all { codes[at + it] == flag[it] }

/** For each code point, whether it is hidden: [isHidden], except in a kept flag, which is passed over whole. */
internal fun hiddenIn(codes: IntArray): BooleanArray {
    val hidden = BooleanArray(codes.size)
    var at = 0
    while (at < codes.size) {
        val flag = keptFlags.firstOrNull { startsWith(codes, at, it) }
        if (flag != null) {
            at += flag.size
        } else {
            hidden[at] = isHidden(codes[at])
            at += 1
        }
    }
    return hidden
}

/** Whether the text holds a hidden character outside the kept flags. */
internal fun hasHidden(raw: String): Boolean = hiddenIn(raw.codePoints().toArray()).any { it }

// Kotlin's whitespace set includes U+001C..U+001F and omits U+0085; Rust uses Unicode White_Space.
internal fun isNodeWhitespace(char: Char): Boolean = when (char.code) {
    in 0x0009..0x000D, 0x0020, 0x0085, 0x00A0, 0x1680, in 0x2000..0x200A,
    0x2028, 0x2029, 0x202F, 0x205F, 0x3000 -> true
    else -> false
}

/** Trim metadata using the node's Unicode White_Space set. */
fun trimNodeWhitespace(raw: String): String = raw.trim(::isNodeWhitespace)

/** A display copy only. The original wire values remain available for signing. */
fun shownLabel(raw: String): String = printable(raw, keepLines = false)
fun shownText(raw: String): String = printable(raw, keepLines = true)

private fun printable(raw: String, keepLines: Boolean): String = buildString {
    val codes = raw.codePoints().toArray()
    val hidden = hiddenIn(codes)
    codes.forEachIndexed { at, code ->
        val keep = keepLines && code in listOf(9, 10, 13)
        appendCodePoint(if ((!keep && hidden[at]) || code in 0xD800..0xDFFF) '?'.code else code)
    }
}

/** How many characters of a sentence another node wrote are drawn; the rest is an ellipsis. */
const val PEER_TEXT_MOST = 200

/**
 * A sentence another node wrote about a node or a team (why a copy could not be renewed), as it is drawn until the node gives a code the app says in its own words: one line (the characters
 * that hide or reorder text, and a line break, are `?`, as in every label), at most [PEER_TEXT_MOST] characters as a person counts them, so a letter with its accent is not cut in the middle,
 * then an ellipsis.
 */
fun peerText(raw: String): String {
    val label = shownLabel(raw)
    val breaks = java.text.BreakIterator.getCharacterInstance().apply { setText(label) }
    var end = breaks.first()
    var count = 0
    while (count < PEER_TEXT_MOST && breaks.next() != java.text.BreakIterator.DONE) {
        end = breaks.current()
        count += 1
    }
    return if (end >= label.length) label else label.substring(0, end).trimEnd() + "…"
}
