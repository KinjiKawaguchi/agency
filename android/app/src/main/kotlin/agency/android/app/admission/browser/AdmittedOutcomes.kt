package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.outcomes.*

/** Measured numbers are accepted only from the delegate and lease that dispatched their read. */
internal class AdmittedOutcomes(private val source: OutcomeReads,
    private val boundary: OrganizationReadBoundary) : OutcomeReads {
    override fun read(org: String): OutcomesRead = try {
        boundary.read {
            source.read(org).also {
                if (it is OutcomesRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (failure: NodeFailure) { OutcomesRead.Failed(failure.reason) }
}
