package agency.android.app.admission.browser

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.outcomes.*

/**
 * The owner's entered numbers under the boundary of the admission they were taken from. A history is read as the other organization reads are. An entry is a write: before it is sent the
 * admission is checked (a failure then is a failure: nothing was sent); after it, a replaced delegate or a disconnect makes it [NumberWrite.NotKnown], as it may have taken effect. A write the
 * node did not take because the sign-in ended ends the admission.
 */
internal class AdmittedOutcomeNumbers(private val source: OutcomeNumbers, private val boundary: OrganizationReadBoundary) : OutcomeNumbers {
    override fun history(org: String, kpi: String): NumberHistoryRead =
        boundary.admitted({ NumberHistoryRead.Failed(it) }, { (it as? NumberHistoryRead.Failed)?.reason }) { source.history(org, kpi) }

    override fun enter(org: String, input: NumberInput): NumberWrite {
        try { boundary.read { } } catch (failure: NodeFailure) { return NumberWrite.Failed(failure.reason) }
        var sent: NumberWrite? = null
        return try {
            boundary.read {
                source.enter(org, input).also {
                    sent = it
                    if (it is NumberWrite.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
                }
            }
        } catch (_: NodeFailure) {
            sent?.takeIf { it is NumberWrite.Failed && it.reason == Failure.NOT_ADMITTED } ?: NumberWrite.NotKnown
        }
    }
}
