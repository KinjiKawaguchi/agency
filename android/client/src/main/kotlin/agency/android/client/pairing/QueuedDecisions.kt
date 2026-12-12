package agency.android.client.pairing

/** A decision of the node's log as far as the count reads it: the org it was made in, the device that signed it (the node leaves that out of an entry it kept before it recorded one), and whether the node still holds it. */
data class LoggedDecision(val org: String, val signer: String?, val isQueued: Boolean)

/** The newest decisions of the node's log, and whether the node gave all it gives (`isFull`: older ones may be left out, so a count of them is a floor). */
data class DecisionLog(val entries: List<LoggedDecision>, val isFull: Boolean)

/** How many decisions the node holds undelivered ("saved, not delivered") divide by whether the device being removed signed them. */
data class QueuedCount(
    /** Held by the node and signed by the device being removed: the node refuses these once it is removed. */
    val signedByDevice: Int,
    /** Held by the node with no signer recorded: the node cannot say whether the device signed them. */
    val notRecorded: Int,
    /** Held by the node and signed by another device: the removal does not touch them. */
    val byOthers: Int,
    /** Whether each count is a floor, because the log was full. */
    val isAtLeast: Boolean,
) {
    val total: Int = signedByDevice + notRecorded + byOthers
}

/** The counts for the device being removed, by its id in each org that lists it: a decision counts for the device only in the org it was made in, under the id the device has there. */
fun queuedCount(log: DecisionLog, device: List<OrgRemoval>): QueuedCount {
    val queued = log.entries.filter { it.isQueued }
    val signedByDevice = queued.count { entry -> device.any { it.org == entry.org && it.deviceId == entry.signer } }
    val notRecorded = queued.count { it.signer == null }
    return QueuedCount(signedByDevice, notRecorded, queued.size - signedByDevice - notRecorded, log.isFull)
}
