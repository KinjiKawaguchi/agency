package agency.android.client.organization

/** Organization reads and viewer identity from one home-node session. */
interface Organizations {
    val outcomes: agency.android.client.organization.outcomes.OutcomeReads? get() = null
    val targetsSupported: Boolean get() = false
    val account: String
    val isGuest: Boolean
    val organizations: List<OrganizationRef>
    /** Absent only for an adapter that cannot yet supply unit pages. */
    val unitBudgets: agency.android.client.organization.budget.UnitBudgetReads? get() = null
    val unitStates: agency.android.client.organization.state.UnitStates? get() = null
    val unitTasks: agency.android.client.organization.tasks.UnitTasks? get() = null
    fun chart(org: String): ChartRead
}
