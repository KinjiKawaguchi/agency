package agency.android.organization.budget

import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.organization.teamsUnder

/** One team of the unit and what its node answered: no answer when its read failed. */
internal data class TeamReading(val unit: ChartUnit, val answer: TeamBudget?)

/**
 * The known spend of some teams and which are not known. A partial team's 0 is not a reading, and answers for different
 * weeks are not added: there is no amount, and `differentWeeks` names the teams that answered for another week than the one
 * most teams answered for, or every team that answered when no week has more teams than another, as the web does.
 */
internal data class Spend(val amount: Double?, val weekStart: String?, val unread: List<ChartUnit>, val differentWeeks: List<ChartUnit>?)

/** The week most of the teams answered for; none when two weeks have as many teams, as no week is then the rest's. */
private fun sharedWeek(weeks: List<String>): String? {
    val counts = weeks.groupingBy { it }.eachCount()
    val most = counts.values.max()
    return counts.filterValues { it == most }.keys.singleOrNull()
}

internal fun spendOf(readings: List<TeamReading>): Spend {
    val known = readings.mapNotNull { one -> one.answer?.takeIf { !it.team.partial }?.let { one.unit to it } }
    val unread = readings.filter { it.answer == null || it.answer.team.partial }.map { it.unit }
    val weeks = known.map { it.second.weekStart }
    if (weeks.distinct().size > 1) {
        // With no shared week every answer's week differs from it, so every team that answered is named.
        val shared = sharedWeek(weeks)
        return Spend(null, null, unread, known.filter { it.second.weekStart != shared }.map { it.first })
    }
    val first = known.firstOrNull() ?: return Spend(null, null, unread, null)
    // A sum past what a number holds is no amount: it says the spend is not known rather than a wrong one.
    val amount = known.sumOf { it.second.team.spentUsd }.takeIf { it.isFinite() }
    return Spend(amount, first.second.weekStart, if (amount == null) readings.map { it.unit } else unread, null)
}

internal data class BreakdownRow(val unit: ChartUnit, val self: Boolean, val spend: Spend)

/** Each child's own subtree, and the unit itself only when its own team spent something known. */
internal fun breakdownOf(chart: OrganizationChart, unit: String, readings: List<TeamReading>): List<BreakdownRow> {
    val children = chart.units.filter { it.parent == unit }
    if (children.isEmpty()) return emptyList()
    val current = chart.units.find { it.id == unit }
    val own = spendOf(readings.filter { it.unit.id == unit })
    val self = if (current?.team == null || (own.amount ?: 0.0) <= 0.0) emptyList() else listOf(BreakdownRow(current, true, own))
    return self + children.map { child ->
        val ids = teamsUnder(chart, child.id).map { it.id }.toSet()
        BreakdownRow(child, false, spendOf(readings.filter { it.unit.id in ids }))
    }
}

/** A unit's budget and how it shares it with the units directly below; `end` is the right edge every bar shares. */
internal data class Allocation(val budget: UnitBudget, val rows: List<Pair<ChartUnit, UnitBudget>>, val given: Long, val end: Long)

/** The chart names the children and the node every amount. A row the node left out is an unread answer: no allocation. */
internal fun allocationOf(chart: OrganizationChart, unit: String, answer: UnitBudgets): Allocation? {
    val budget = answer.units.find { it.unit == unit } ?: return null
    val rows = chart.units.filter { it.parent == unit }.map { child -> child to (answer.units.find { it.unit == child.id } ?: return null) }
    // Absence means no child has a budget: only that known empty split is 0.
    val given = budget.givenUsd ?: 0L
    return Allocation(budget, rows, given, budget.capUsd?.let { maxOf(it, given) } ?: given)
}
