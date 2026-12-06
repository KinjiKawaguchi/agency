package agency.android.client.organization

/** Organization reads and viewer identity from one home-node session. */
interface Organizations {
    val account: String
    val isGuest: Boolean
    val organizations: List<OrganizationRef>
    fun chart(org: String): ChartRead
}
