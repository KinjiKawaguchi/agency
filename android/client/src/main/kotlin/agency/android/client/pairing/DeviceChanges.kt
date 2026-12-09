package agency.android.client.pairing

import agency.android.client.node.Failure

/** What the node says of a device change it took: it was written by this node (the root's), delivered to the root's node, held there for its owner's signature, or queued. */
enum class DeviceChangeOutcome { APPLIED, DELIVERED, PENDING, QUEUED }

/** The owner's own signed change of the account's devices, sent to the admitted home node only (`POST /api/devices/changes`). The body is the signed document as the signing library gave it. */
interface DeviceChanges {
    fun send(signedChange: String): DeviceChangeResult
}

/**
 * What a send came to. [Taken] is a 200 whose answer is one of the four outcomes (`message` is what the node said of a change that is held or queued, made printable and cut); [Refused] is the
 * node's answer of a refusal (its status and its reason, made printable); [Failed] is a send that did not take: nothing was sent, or the node did not take it because the sign-in ended;
 * [NotKnown] is a send whose answer did not come, or came as one that says none of the four: it may have taken effect, and what the node holds is to be read again.
 */
sealed interface DeviceChangeResult {
    data class Taken(val outcome: DeviceChangeOutcome, val message: String?) : DeviceChangeResult
    data class Refused(val status: Int, val reason: String) : DeviceChangeResult
    data class Failed(val reason: Failure) : DeviceChangeResult
    data object NotKnown : DeviceChangeResult
}
