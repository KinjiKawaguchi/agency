package agency.android.organization.budget

import agency.android.client.organization.ChartUnit
import agency.android.client.organization.budget.*
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** This week's spend: the unit's own frame where the node reads units' budgets, else what its teams spent, added. */
@Composable
internal fun WeeklySection(unit: String, teams: List<ChartUnit>, readings: BudgetReadings, ui: BudgetUi) =
    BudgetSection(ui.words.text("budget.weekly"), "budget-weekly") {
        when (val units = readings.units) {
            Reading.Loading -> BudgetLoading()
            is Reading.Complete -> when (val answer = units.value) {
                is BudgetRead.Ready -> answer.answer.units.find { it.unit == unit }
                    ?.let { UnitWeekly(it, answer.answer.weekStart, ui) } ?: BudgetFailed(ui)
                BudgetRead.Denied -> TeamWeekly(readings.spend, teams, ui)
                is BudgetRead.Failed -> BudgetFailed(ui)
            }
            else -> BudgetFailed(ui)
        }
    }

/** The node's row for the unit: its state is the node's word, and a partial spend never has an exact remainder. */
@Composable
private fun UnitWeekly(row: UnitBudget, weekStart: String, ui: BudgetUi) {
    val (words, format) = ui
    val spent = format.money(row.spentUsd)
    Muted(words.text("budget.since", "date" to format.day(weekStart)))
    val cap = row.capUsd
    if (cap == null) Muted(words.text("budget.noBudget"))
    if (row.partial) Text(words.text("budget.partial"))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(spent, Modifier.testTag("budget-spent"), style = MaterialTheme.typography.headlineSmall)
        if (cap != null) Muted(words.text("budget.cap", "amount" to format.money(cap)))
    }
    if (cap == null) return
    val capText = format.money(cap)
    val over = row.state == BudgetState.OVER
    // The end is what was spent once it is past the budget; within it, the budget's line is at the end and names it.
    BudgetGauge(words.text("budget.spentAgainst", "cap" to capText, "spent" to spent), row.spentUsd, maxOf(cap.toDouble(), row.spentUsd),
        "$0", words.text("budget.spentTotal", "amount" to spent),
        GaugeLimit(cap.toDouble(), words.text("budget.capPercent", "amount" to capText), over))
    if (!row.partial) {
        // The excess is said only when it is more than the money format shows as nothing.
        val excess = (row.spentUsd - cap).takeIf { it > 0 }?.let(format::money)?.takeIf { it != format.money(0L) }
        if (!over) Text(words.text("budget.remaining", "amount" to format.money(maxOf(0.0, cap - row.spentUsd))))
        else if (excess != null) Text(words.text("budget.beyond", "amount" to excess))
    }
    if (over) Notice(Modifier.testTag("budget-over")) {
        Text(words.text("budget.overSpend"), fontWeight = FontWeight.Bold)
        Text(words.text("budget.overSpendDetail", "cap" to capText, "spent" to spent))
    }
}

/** What the unit's teams spent, added only within one week; a team that was not read is named, never counted as 0. */
@Composable
private fun TeamWeekly(reading: SpendReading, teams: List<ChartUnit>, ui: BudgetUi) {
    val readings = teamReadingsOf(reading, teams)
    if (reading == Reading.Loading) return BudgetLoading()
    if (readings == null) return BudgetFailed(ui)
    val (words, format) = ui
    val total = spendOf(readings)
    total.weekStart?.let { Muted(words.text("budget.since", "date" to format.day(it))) }
    Muted(words.text("budget.noBudget"))
    val amount = total.amount
    if (amount != null) Text(format.wholeMoney(amount), Modifier.testTag("budget-spent"), style = MaterialTheme.typography.headlineSmall)
    else if (total.differentWeeks == null) Text(words.text("budget.noSpend"))
    total.differentWeeks?.let { Notice { Text(words.text("budget.differentWeeks", "names" to format.names(it.map { one -> shownLabel(one.label) }))) } }
    if (total.unread.isNotEmpty()) Notice(Modifier.testTag("budget-unread")) {
        Text(words.text("budget.unread", "names" to format.names(total.unread.map { shownLabel(it.label) })))
        if (amount != null) Text(words.text("budget.partial"))
        TextButton(ui.onRetry, Modifier.testTag("budget-retry")) { Text(words.text("retry")) }
    }
}
