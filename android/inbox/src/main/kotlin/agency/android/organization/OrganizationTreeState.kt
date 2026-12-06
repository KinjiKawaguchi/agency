package agency.android.organization

import agency.android.client.organization.*
import agency.android.client.reading.Reading

/** Organization reads use the shared Reading states; the host owns admission, fetching and retry. */
typealias OrganizationTreeRead = Reading<List<OrganizationBranch>, String>
typealias OrganizationBranchRead = Reading<ChartRead, String>

data class OrganizationBranch(val org: OrganizationRef, val state: OrganizationBranchRead)
