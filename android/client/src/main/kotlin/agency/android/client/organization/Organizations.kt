package agency.android.client.organization

/** Organization reads and viewer identity from one home-node session. */
interface Organizations {
    val account: String
    val isGuest: Boolean
    val organizations: List<OrganizationRef>
    /** Absent only for an adapter that cannot yet supply unit pages. */
    val unitPage: UnitPageReads? get() = null
    fun chart(org: String): ChartRead
}
