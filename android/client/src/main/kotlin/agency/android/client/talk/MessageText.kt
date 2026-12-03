package agency.android.client.talk

import agency.android.client.node.Failure
import agency.android.client.node.requireNode
import agency.android.client.text.hiddenIn
import agency.android.client.text.isNodeWhitespace

/** Validate the exact text to sign. Trimming a draft belongs before this boundary. */
fun checkedMessageText(raw: String): String {
    val codes = raw.codePoints().toArray()
    requireNode(codes.size in 1..4000, Failure.INVALID_INPUT)
    requireNode(raw.any { !isNodeWhitespace(it) }, Failure.INVALID_INPUT)
    val hidden = hiddenIn(codes)
    requireNode(codes.indices.none { at ->
        codes[at] in 0xD800..0xDFFF || (hidden[at] && codes[at] != 9 && codes[at] != 10)
    }, Failure.INVALID_INPUT)
    return raw
}
