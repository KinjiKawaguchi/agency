package agency.android.organization

import agency.android.client.organization.*

/** Read states contain no stand-in empty chart. The host owns admission, fetching and retry. */
sealed interface OrganizationTreeRead {
    data object Loading : OrganizationTreeRead
    data object Failed : OrganizationTreeRead
    data class Ready(val branches: List<OrganizationBranch>) : OrganizationTreeRead
}

data class OrganizationBranch(val org: OrganizationRef, val state: OrganizationBranchRead)
sealed interface OrganizationBranchRead {
    data object Loading : OrganizationBranchRead
    data class Answer(val chart: ChartRead) : OrganizationBranchRead
}
