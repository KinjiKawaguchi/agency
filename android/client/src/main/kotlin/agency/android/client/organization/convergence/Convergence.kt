package agency.android.client.organization.convergence

import agency.android.client.inbox.ReasonCode
import agency.android.client.node.Failure

/**
 * Which version of one org's definition each of its nodes holds (docs/protocol.md, "Convergence"), read only from the admitted home node,
 * for the owner. Nothing here works out a version or a lateness: the node did.
 */
fun interface ConvergenceReads { fun read(org: String): ConvergenceRead }

sealed interface ConvergenceRead {
    data class Ready(val answer: OrgConvergence) : ConvergenceRead
    /** Nothing to show: a guest, a node without `convergence`, an org of no account, or one that answered 403 or 404. */
    data object Denied : ConvergenceRead
    data class Failed(val reason: Failure) : ConvergenceRead
}

/** The newest version any node answered with, and each node, the home node first, then the others by origin, as the node gave them. */
data class OrgConvergence(val org: String, val newest: NewestVersion, val nodes: List<ConvergenceNode>)

/** `since` is when the first node held `version`, as the node wrote it; null when none of them said. */
data class NewestVersion(val version: Long, val since: String?)

/** A node as the home node knows it: `origin` and `label` are its own records, made printable. */
data class ConvergenceNode(val origin: String, val label: String, val isHome: Boolean, val state: NodeConvergenceState)

sealed interface NodeConvergenceState {
    /** The node answered. `isLate` is the node's, never worked out here; `tookAt` is null when the node kept no note. */
    data class Read(val version: Long, val tookAt: String?, val isLate: Boolean, val teams: List<TeamConvergence>) : NodeConvergenceState
    /** Why there is none. `code` is the node's closed list; `reason` is the sentence it wrote, drawn only when the app does not know `code`. */
    data class Unreachable(val reason: String, val code: ReasonCode) : NodeConvergenceState
    data class NotOffered(val release: String) : NodeConvergenceState
}

data class TeamConvergence(val team: String, val state: TeamState)

sealed interface TeamState {
    /** `applied` is the version the runtime said it applied; null while it has said none. */
    data class Running(val applied: Long?) : TeamState
    data object NotStarted : TeamState
    data object NotConfigured : TeamState
    /** A state a newer node writes: read, never drawn. */
    data object Unknown : TeamState
}
