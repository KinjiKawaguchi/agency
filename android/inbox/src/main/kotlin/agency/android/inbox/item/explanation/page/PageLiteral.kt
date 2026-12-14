package agency.android.inbox.item.explanation.page

/**
 * The most characters one evaluation carries: a page, its libraries and its fallback arrive in the relay as one string literal, and above this bound the page ends with its fallback
 * instead of being sent in pieces.
 */
internal const val MOST_EVALUATION_CHARACTERS = 4_000_000

private const val HEX = "0123456789abcdef"

/**
 * [text] as a script string literal (the same text as a JSON string): the quotes, the backslash and every character outside printable ASCII are escaped, so that nothing in it can end the
 * literal or the script it sits in, and the line and paragraph separators (U+2028, U+2029) are never written raw. Surrogates are written as the two units they are.
 */
internal fun scriptLiteral(text: String): String = buildString(text.length + 2) {
    append('"')
    for (unit in text) {
        when {
            unit == '"' -> append("\\\"")
            unit == '\\' -> append("\\\\")
            unit.code in 0x20..0x7e && unit != '<' && unit != '&' -> append(unit)
            else -> append("\\u").append(HEX[unit.code shr 12]).append(HEX[(unit.code shr 8) and 15]).append(HEX[(unit.code shr 4) and 15]).append(HEX[unit.code and 15])
        }
    }
    append('"')
}
