package agency.android.client.organization

/** Organization reads and viewer identity from one home-node session. */
interface Organizations {
    val account: String
    val isGuest: Boolean
    val organizations: List<OrganizationRef>
    /** Absent only for an adapter that cannot yet supply unit pages. */
    val unitPage: UnitPageReads? get() = null
    /** The owner's read of an org's people; absent for an adapter or a node that does not serve it. */
    val members: agency.android.client.organization.members.OrgMembersSource? get() = null
    /** The owner's read of an org's history; absent for an adapter or a node that does not serve it. */
    val history: agency.android.client.organization.history.OrgHistorySource? get() = null
    /** The owner's read of whether each org has a recovery key; absent for an adapter that cannot read it. */
    val recoveryKeys: agency.android.client.organization.recovery.RecoveryKeysSource? get() = null
    fun chart(org: String): ChartRead
}
