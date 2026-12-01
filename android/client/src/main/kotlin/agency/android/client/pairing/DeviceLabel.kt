package agency.android.client.pairing

import agency.android.client.node.Failure
import agency.android.client.node.requireNode
import agency.android.client.text.isHidden

/** Matches request_device_as: trim Unicode White_Space, then label_ok_to_write. */
internal fun deviceLabel(raw: String): String {
    val label = raw.trim(::isNodeWhitespace)
    requireNode(label.codePointCount(0, label.length) in 1..80, Failure.INVALID_DEVICE_LABEL)
    requireNode(label.codePoints().noneMatch { it in 0xD800..0xDFFF || isHidden(it) }, Failure.INVALID_DEVICE_LABEL)
    return label
}

// Kotlin's whitespace set includes U+001C..U+001F and omits U+0085; Rust uses Unicode White_Space.
private fun isNodeWhitespace(char: Char): Boolean = when (char.code) {
    in 0x0009..0x000D, 0x0020, 0x0085, 0x00A0, 0x1680, in 0x2000..0x200A,
    0x2028, 0x2029, 0x202F, 0x205F, 0x3000 -> true
    else -> false
}
