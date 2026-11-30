package agency.android.client.pairing

import agency.android.client.node.Failure
import agency.android.client.node.requireNode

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

// Pinned by testdata/label-hidden-chars.json, including allowed script and emoji joiners.
private fun isHidden(code: Int): Boolean = when (code) {
    in 0x0000..0x001F, in 0x007F..0x009F, 0x00AD, 0x061C, 0x180E, 0x200B,
    in 0x200E..0x200F, in 0x2028..0x2029, in 0x202A..0x202E, in 0x2060..0x206F,
    0xFEFF, in 0xFFF9..0xFFFB, 0xE0001 -> true
    else -> false
}
