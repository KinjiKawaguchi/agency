package agency.android.client.organization

import agency.android.client.organization.budget.BudgetReads
import agency.android.client.organization.convergence.ConvergenceReads
import agency.android.client.organization.custody.TeamTalkCustody
import agency.android.client.organization.budget.FundingReads
import agency.android.client.organization.outcomes.OutcomeNumbers
import agency.android.client.organization.outcomes.OutcomesReads
import agency.android.client.organization.plugins.OrgMarks
import agency.android.client.organization.plugins.UnitPluginSpecs
import agency.android.client.organization.plugins.UnitPluginWrites
import agency.android.client.organization.plugins.UnitPlugins
import agency.android.client.organization.progress.ProjectProgressReads
import agency.android.client.organization.state.UnitStates
import agency.android.client.organization.tasks.UnitTasks
import agency.android.client.organization.targets.UnitTargetChanges

/**
 * Every read a unit page asks of its home node, as one value: the page takes it whole, and the admission puts each read of it under its
 * boundary in one place. The states are what a page cannot do without; a read the node or the adapter does not give is absent.
 */
data class UnitPageReads(
    val states: UnitStates,
    val tasks: UnitTasks? = null,
    val progress: ProjectProgressReads? = null,
    val budgets: BudgetReads? = null,
    val funding: FundingReads? = null,
    val outcomes: OutcomesReads? = null,
    val outcomeNumbers: OutcomeNumbers? = null,
    val plugins: UnitPlugins? = null,
    val pluginSpecs: UnitPluginSpecs? = null,
    val pluginWrites: UnitPluginWrites? = null,
    val marks: OrgMarks? = null,
    val convergence: ConvergenceReads? = null,
    val targets: UnitTargetChanges? = null,
    val kpiAdds: agency.android.client.organization.kpis.OrgKpiAdds? = null,
    val talkCustody: TeamTalkCustody? = null,
)
