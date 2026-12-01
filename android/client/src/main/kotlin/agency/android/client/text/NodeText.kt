package agency.android.client.text

// Shared by input validation and display; pinned by testdata/label-hidden-chars.json.
internal fun isHidden(code: Int): Boolean = when (code) {
    in 0x0000..0x001F, in 0x007F..0x009F, 0x00AD, 0x061C, 0x180E, 0x200B,
    in 0x200E..0x200F, in 0x2028..0x2029, in 0x202A..0x202E, in 0x2060..0x206F,
    0xFEFF, in 0xFFF9..0xFFFB, 0xE0001 -> true
    else -> false
}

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
    raw.codePoints().forEach { code ->
        val keep = keepLines && code in listOf(9, 10, 13)
        appendCodePoint(if ((!keep && isHidden(code)) || code in 0xD800..0xDFFF) '?'.code else code)
    }
}
