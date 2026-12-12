package agency.android.client.held

import agency.android.client.organization.ChartRead
import agency.android.client.organization.Organizations
import agency.android.client.organization.budget.BudgetRead
import agency.android.client.organization.budget.UnitBudgets

/** A unit's target for a KPI as the org holds it now: the decimal text of the value and the day it is for. */
data class HeldTarget(val value: String, val by: String)

/**
 * What the app knows of the names and present values a held change refers to, from what it has read of the org: a unit, a team and a KPI by the name the org gives it, and the present target and
 * weekly budget of a unit. Each answers nothing for what was not read or is not there, and the change is then said with the id, or in the node's own words.
 */
data class HeldNames(
    val units: Map<String, String> = emptyMap(), val teams: Map<String, String> = emptyMap(), val kpis: Map<String, String> = emptyMap(),
    val targets: Map<String, HeldTarget> = emptyMap(), val budgets: Map<String, Long> = emptyMap(),
) {
    fun unit(org: String, id: String): String? = units[key(org, id)]
    /** A team is named as the account's list names it, or as the unit of the same id is: a unit a harness runs is a team of its id. */
    fun team(org: String, id: String): String? = teams[key(org, id)] ?: unit(org, id)
    fun kpi(org: String, id: String): String? = kpis[key(org, id)]
    fun target(org: String, unit: String, kpi: String): HeldTarget? = targets[key(org, unit, kpi)]
    fun budget(org: String, unit: String): Long? = budgets[key(org, unit)]

    companion object {
        val NONE = HeldNames()
        /** The key of a thing that belongs to an org: the same id is another thing in another org. */
        fun key(org: String, vararg ids: String): String = (listOf(org) + ids).joinToString("/")

        /** The kinds of held change that are worded from the org's names (those beyond the four that name a member or a device). */
        fun needsNames(kind: String?): Boolean = kind in setOf("setAim", "clearAim", "setTarget", "clearTarget", "setUnitBudget", "clearUnitBudget", "setTalkCustody", "unitChange")

        /**
         * The names for the orgs that hold a change that needs them, from the chart (the units' names and targets and the KPIs they name) and the units' budgets, as far as the node answers: a
         * read that does not come is left out. Blocking; nothing is read for an org with no such change.
         */
        fun read(organizations: Organizations, changes: List<HeldFields>): HeldNames {
            val orgs = changes.filter { needsNames(it.kind) }.map { it.org }.toSet()
            var names = NONE
            for (org in orgs) {
                val chart = (runCatching { organizations.chart(org) }.getOrNull() as? ChartRead.Ready)?.chart
                if (chart != null) names = names.copy(
                    units = names.units + chart.units.associate { key(org, it.id) to it.label },
                    kpis = names.kpis + chart.kpis.associate { key(org, it.id) to it.label },
                    targets = names.targets + chart.units.flatMap { unit -> unit.targets.map { key(org, unit.id, it.kpi) to HeldTarget(it.value, it.by) } },
                )
                val budgets = organizations.unitPage?.budgets?.let { runCatching { it.units(org) }.getOrNull() } as? BudgetRead.Ready<UnitBudgets>
                if (budgets != null) names = names.copy(budgets = names.budgets + budgets.answer.units.mapNotNull { row ->
                    row.unit?.let { unit -> row.capUsd?.let { key(org, unit) to it } } })
            }
            return names
        }
    }
}
