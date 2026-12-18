package agency.android.client.organization.targets

import agency.android.client.node.Failure
import agency.android.client.organization.ChartKpi

/**
 * The owner's change of a unit's targets (`docs/protocol.md`, "A target, from the owner's client"): asked of the node that holds the org's root key, which holds it for the root key to
 * sign. Only the owner's session toward a node that lists `targetChanges` has one; the app never signs the change.
 */
interface UnitTargetChanges {
    /** What the sheet is made from: the KPIs the definition lists, and the changes of this unit's targets that wait for the root key. */
    fun read(org: String, unit: String): TargetChangesRead
    fun set(org: String, unit: String, kpi: String, value: String, by: String): TargetWrite
    fun clear(org: String, unit: String, kpi: String): TargetWrite
}

/** A change of one KPI's target on a unit that waits for the root key: [value] and [by] for a target set, neither for one taken out. */
data class HeldTargetChange(val id: String, val kpi: String, val isClear: Boolean, val value: String? = null, val by: String? = null)

/** [Denied] is the node's or the app's no (not the owner of this org's root): nothing is offered, and nothing is said. */
sealed interface TargetChangesRead {
    data class Ready(val kpis: List<ChartKpi>, val held: List<HeldTargetChange>) : TargetChangesRead
    data object Denied : TargetChangesRead
    data class Failed(val reason: Failure) : TargetChangesRead
}

/**
 * What a request came to. [Held] is a 202: the change waits for the root key, and is not made; [Changed] a 200 with the version the root key signed at once. [Refused] is the node's
 * refusal (its status and its reason, made printable); [Failed] a request that did not go out or that the node did not take; [NotKnown] one whose answer did not come, or came as one
 * that says neither: it may have been taken.
 */
sealed interface TargetWrite {
    data class Held(val handle: String) : TargetWrite
    data class Changed(val version: Long) : TargetWrite
    data class Refused(val status: Int, val reason: String) : TargetWrite
    data class Failed(val reason: Failure) : TargetWrite
    data object NotKnown : TargetWrite
}
