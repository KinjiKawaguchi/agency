package agency.android.organization.budget

import agency.android.client.organization.*
import agency.android.client.organization.budget.*

private fun unit(id: String, label: String, parent: String?, team: Boolean) =
    ChartUnit(id, label, parent, null, if (team) ChartTeam("https://node.example") else null, ChartHolds(0, 0), null, null)

/** Product runs a team and holds Dev (no team of its own: App and Web) and Studio. */
internal fun budgetChart() = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(
    unit("product", "Product", null, true), unit("dev", "Dev", "product", false),
    unit("app", "App", "dev", true), unit("web", "Web", "dev", true), unit("studio", "Studio", "product", true)), emptyList())

internal fun teamBudget(spent: Double, week: String = "2026-11-30", partial: Boolean = false) =
    TeamBudget(week, BudgetPart(spent, null, BudgetState.OK, partial), BudgetPart(spent, null, BudgetState.OK, false))

internal fun row(unit: String?, spent: Double, cap: Long? = null, state: BudgetState? = cap?.let { BudgetState.OK },
    partial: Boolean = false, given: Long? = null) =
    UnitBudget(unit, spent, cap, state, partial, given, cap != null && given != null && given > cap)

internal fun unitBudgets(vararg rows: UnitBudget) = UnitBudgets("acme", "2026-11-30", "2026-12-02T10:00:00Z", row(null, 1.0), rows.toList())

/** The unit's own budget 1000 given 800 to Dev (500) and Studio (300); Dev gave App 200 and Web 400, more than it has. */
internal fun sampleBudgets() = unitBudgets(row("product", 604.5, 1000, partial = true, given = 800),
    row("dev", 430.25, 500, BudgetState.WARNING, given = 600), row("app", 170.0, 200, BudgetState.WARNING),
    row("web", 260.25, 400), row("studio", 0.0, 300))
