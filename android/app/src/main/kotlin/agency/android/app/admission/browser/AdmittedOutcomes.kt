package agency.android.app.admission.browser

import agency.android.client.organization.outcomes.*

/** The owner's numbers under the same boundary as the other organization reads: the answer belongs to the admission and delegate that asked. */
internal class AdmittedOutcomes(private val source: OutcomesReads, private val boundary: OrganizationReadBoundary) : OutcomesReads {
    override fun org(org: String, days: Int): OutcomesRead =
        boundary.admitted({ OutcomesRead.Failed(it) }, { (it as? OutcomesRead.Failed)?.reason }) { source.org(org, days) }
}
