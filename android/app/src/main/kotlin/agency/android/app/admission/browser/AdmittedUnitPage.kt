package agency.android.app.admission.browser

import agency.android.client.organization.UnitPageReads

/**
 * Every read of a unit page under the one boundary of the admission it was taken from. A read added to [UnitPageReads] is named here, and
 * `AdmittedUnitPageTest` fails for one that is not: it would run outside the boundary.
 */
internal fun UnitPageReads.admitted(boundary: OrganizationReadBoundary) = UnitPageReads(
    states = AdmittedUnitStates(states, boundary),
    tasks = tasks?.let { AdmittedUnitTasks(it, boundary) },
    progress = progress?.let { AdmittedProjectProgress(it, boundary) },
    budgets = budgets?.let { AdmittedBudgets(it, boundary) },
    funding = funding?.let { AdmittedFunding(it, boundary) },
    outcomes = outcomes?.let { AdmittedOutcomes(it, boundary) },
    outcomeNumbers = outcomeNumbers?.let { AdmittedOutcomeNumbers(it, boundary) },
    plugins = plugins?.let { AdmittedUnitPlugins(it, boundary) },
    pluginSpecs = pluginSpecs?.let { AdmittedUnitPluginSpecs(it, boundary) },
    pluginWrites = pluginWrites?.let { AdmittedUnitPluginWrites(it, boundary) },
    marks = marks?.let { AdmittedOrgMarks(it, boundary) },
    convergence = convergence?.let { AdmittedConvergence(it, boundary) },
    targets = targets?.let { AdmittedTargetChanges(it, boundary) },
    kpiAdds = kpiAdds?.let { AdmittedKpiAdds(it, boundary) },
    talkCustody = talkCustody?.let { AdmittedTalkCustody(it, boundary) })
