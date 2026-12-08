package agency.android.client.organization

/** Organization reads and viewer identity from one home-node session. */
interface Organizations {
    val account: String
    val isGuest: Boolean
    val organizations: List<OrganizationRef>
    /** Absent only for an adapter that cannot yet supply unit pages. */
    val unitStates: agency.android.client.organization.state.UnitStates? get() = null
    val unitTasks: agency.android.client.organization.tasks.UnitTasks? get() = null
    val projectProgress: agency.android.client.organization.progress.ProjectProgressReads? get() = null
    val budgets: agency.android.client.organization.budget.BudgetReads? get() = null
    val funding: agency.android.client.organization.budget.FundingReads? get() = null
    val outcomes: agency.android.client.organization.outcomes.OutcomesReads? get() = null
    fun chart(org: String): ChartRead
}
