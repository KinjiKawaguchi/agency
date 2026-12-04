package agency.android.organization.budget

import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.client.node.*
import agency.android.organization.teamsUnder

internal data class TeamSpend(val unit: ChartUnit, val reading: BudgetRead<TeamBudget>)
internal data class Spend(val amount: Double?, val weekStart: String?, val unread: List<ChartUnit>, val differentWeeks: List<ChartUnit>)
internal data class SpendRow(val unit: ChartUnit, val self: Boolean, val spend: Spend)
internal data class AllocationRow(val unit: ChartUnit, val budget: UnitBudget)
internal data class Allocation(val budget: UnitBudget, val rows: List<AllocationRow>, val given: Long, val end: Double)

/** Partial team spend is unknown; unlike unit spend, it is not a lower bound. */
internal fun spendOf(readings: List<TeamSpend>): Spend {
    val known = readings.mapNotNull { one ->
        (one.reading as? BudgetRead.Ready)?.value?.takeUnless { it.team.partial }?.let { one.unit to it }
    }
    val unread = readings.filter { one -> known.none { it.first.id == one.unit.id } }.map { it.unit }
    if (known.map { it.second.weekStart }.distinct().size > 1) return Spend(null, null, unread, known.map { it.first })
    if (known.isEmpty()) return Spend(null, null, unread, emptyList())
    val amount = known.sumOf { it.second.team.spent }
    if (!amount.isFinite()) throw NodeFailure(Failure.INVALID_RESPONSE)
    return Spend(amount, known.first().second.weekStart, unread, emptyList())
}

internal fun allocationOf(chart: OrganizationChart, unit: String, answer: UnitBudgets): Allocation {
    fun row(id: String) = answer.units.find { it.unit == id } ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val budget = row(unit)
    val rows = chart.units.filter { it.parent == unit }.map { AllocationRow(it, row(it.id)) }
    // The protocol omits given only when no child has a budget; that is a known empty allocation.
    val given = budget.given ?: 0L
    val end = budget.amount.cap?.let { maxOf(it, given) } ?: given
    return Allocation(budget, rows, given, end.toDouble())
}

internal fun breakdownOf(chart: OrganizationChart, unit: String, readings: List<TeamSpend>): List<SpendRow> {
    val children = chart.units.filter { it.parent == unit }
    if (children.isEmpty()) return emptyList()
    val current = chart.units.find { it.id == unit }
    val own = spendOf(readings.filter { it.unit.id == unit })
    val self = if (current?.team != null && own.amount != null && own.amount > 0) listOf(SpendRow(current, true, own)) else emptyList()
    return self + children.map { child ->
        val ids = teamsUnder(chart, child.id).map { it.id }.toSet()
        SpendRow(child, false, spendOf(readings.filter { it.unit.id in ids }))
    }
}

internal fun thresholdOf(data: BudgetFunding, node: FundingNode, source: String): Int? =
    if (node.isHome) data.thresholds[source] else null

internal fun sameAsOf(data: BudgetFunding, source: FundingSource): List<Pair<String, String>> = source.sameAs.map { same ->
    val node = data.nodes.find { it.origin == same.origin }
    val other = (node?.reading as? FundingReading.Read)?.sources?.find { it.id == same.source }
    (other?.label ?: same.source) to (node?.label ?: same.origin)
}
