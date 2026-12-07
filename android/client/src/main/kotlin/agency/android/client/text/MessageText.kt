package agency.android.client.text

/** The most characters (code points) of a message, the node's and the harness's limit (`testdata/conversation-text.json`). */
const val MAX_MESSAGE_CHARACTERS = 4000

/** What keeps a text from being signed as a message: nothing written, more than [MAX_MESSAGE_CHARACTERS], or a hidden character. */
enum class MessageTextProblem { EMPTY, TOO_LONG, HIDDEN }

/** The text a message signs: what was written, trimmed with the node's Unicode White_Space set. */
fun messageText(raw: String): String = trimNodeWhitespace(raw)

/**
 * What is wrong with [raw] as the text of a message, or null when [messageText] of it may be signed. A client refuses what the
 * node and the harness would (docs/protocol.md, "Messages to agents"), so that nothing it signs is refused later: a control
 * character other than a line feed and a tab, and a character that hides or reorders a line ([hiddenIn]), since the text goes
 * into an agent's session. A surrogate that is not half of a pair is refused as a hidden character too: a node reads Unicode
 * scalar values only, so it never reaches the node as the text that was written (`testdata/message-text-surrogates.json`).
 */
fun messageTextProblem(raw: String): MessageTextProblem? {
    val text = messageText(raw)
    if (text.isEmpty()) return MessageTextProblem.EMPTY
    val codes = text.codePoints().toArray()
    if (codes.size > MAX_MESSAGE_CHARACTERS) return MessageTextProblem.TOO_LONG
    // `codePoints` gives a surrogate that is not half of a pair as a code point of its own, in U+D800..U+DFFF.
    if (codes.any { it in 0xD800..0xDFFF }) return MessageTextProblem.HIDDEN
    val hidden = hiddenIn(codes)
    val isHidden = codes.indices.any { hidden[it] && codes[it] != '\n'.code && codes[it] != '\t'.code }
    return if (isHidden) MessageTextProblem.HIDDEN else null
}
