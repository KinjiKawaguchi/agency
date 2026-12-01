package agency.android.client.pairing

import agency.android.client.node.Failure
import agency.android.client.node.requireNode
import agency.android.client.text.isHidden
import agency.android.client.text.isNodeWhitespace

/** Matches request_device_as: trim Unicode White_Space, then label_ok_to_write. */
internal fun deviceLabel(raw: String): String {
    val label = raw.trim(::isNodeWhitespace)
    requireNode(label.codePointCount(0, label.length) in 1..80, Failure.INVALID_DEVICE_LABEL)
    requireNode(label.codePoints().noneMatch { it in 0xD800..0xDFFF || isHidden(it) }, Failure.INVALID_DEVICE_LABEL)
    return label
}
