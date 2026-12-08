package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.outcomes.*

/** The owner's numbers under the same boundary as the other organization reads: the answer belongs to the admission and delegate that asked. */
internal class AdmittedOutcomes(private val source: OutcomesReads, private val boundary: OrganizationReadBoundary) : OutcomesReads {
    override fun org(org: String, days: Int): OutcomesRead = try {
        boundary.read {
            source.org(org, days).also {
                if (it is OutcomesRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (failure: NodeFailure) { OutcomesRead.Failed(failure.reason) }
}
