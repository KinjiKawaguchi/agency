package agency.android.app.admission.browser

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.targets.*

/**
 * The owner's target changes under the boundary of the admission they were started under. A read is the boundary's read. A request is checked against the admission before it is sent
 * (a failure then is a failure: nothing was sent); after it, a replaced delegate or a disconnect makes it [TargetWrite.NotKnown], since it may have been taken. A request the node did not
 * take because the sign-in ended ends the admission.
 */
internal class AdmittedTargetChanges(private val source: UnitTargetChanges, private val boundary: OrganizationReadBoundary) : UnitTargetChanges {
    override fun read(org: String, unit: String): TargetChangesRead =
        boundary.admitted({ TargetChangesRead.Failed(it) }, { (it as? TargetChangesRead.Failed)?.reason }) { source.read(org, unit) }

    override fun set(org: String, unit: String, kpi: String, value: String, by: String): TargetWrite = admittedWrite { source.set(org, unit, kpi, value, by) }
    override fun clear(org: String, unit: String, kpi: String): TargetWrite = admittedWrite { source.clear(org, unit, kpi) }

    private fun admittedWrite(call: () -> TargetWrite): TargetWrite {
        try { boundary.read { } } catch (failure: NodeFailure) { return TargetWrite.Failed(failure.reason) }
        var sent: TargetWrite? = null
        return try {
            boundary.read {
                call().also {
                    sent = it
                    if (it is TargetWrite.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
                }
            }
        } catch (_: NodeFailure) {
            sent?.takeIf { it is TargetWrite.Failed && it.reason == Failure.NOT_ADMITTED } ?: TargetWrite.NotKnown
        }
    }
}
