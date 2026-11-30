package agency.android.client.node

/** Fixed messages keep response bodies, addresses and credentials out of logs and screens. */
enum class Failure {
    INVALID_ADDRESS, INVALID_INPUT, TRANSPORT, INVALID_RESPONSE, UPDATE_APP, UPDATE_NODE,
    NOT_ADMITTED, REJECTED, PAIRING_MISMATCH, CUSTODY_UNSUPPORTED, INVALID_DEVICE_LABEL,
}

class NodeFailure(val reason: Failure) : Exception(when (reason) {
    Failure.INVALID_DEVICE_LABEL -> "Use 1 to 80 characters for the device label, with no hidden characters."
    else -> reason.name
})

internal fun requireNode(condition: Boolean, reason: Failure = Failure.INVALID_RESPONSE) {
    if (!condition) throw NodeFailure(reason)
}
