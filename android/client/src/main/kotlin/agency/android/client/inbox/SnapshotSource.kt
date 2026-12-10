package agency.android.client.inbox

import agency.android.client.node.requireNode
import kotlinx.serialization.Serializable

enum class SnapshotSourceKind { LOCAL, REPLICA, UNKNOWN }

/** The node's read state travels with its kept view, including a failed replica refresh. */
@Serializable
data class SnapshotSource(
    val kind: String,
    val fetchedAt: String? = null,
    val triedAt: String? = null,
    val error: String? = null,
    /** The code the node gave next to [error]; read with [reasonCode]. */
    val errorCode: String? = null,
) {
    init {
        requireNode(kind != "replica" || triedAt != null)
    }

    /** The code of why the last read failed: none when the node gave none, [ReasonCode.UNKNOWN] for a code this app does not know. */
    val reasonCode: ReasonCode? get() = ReasonCode.read(errorCode)

    /** Unknown sources give no assurance of freshness. */
    val knownKind: SnapshotSourceKind get() = when (kind) {
        "local" -> SnapshotSourceKind.LOCAL
        "replica" -> SnapshotSourceKind.REPLICA
        else -> SnapshotSourceKind.UNKNOWN
    }
}
