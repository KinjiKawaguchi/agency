package agency.android.organization.budget

import agency.android.client.organization.budget.BudgetAmount
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.dp

@Composable
internal fun BudgetWeekly(week: String, row: BudgetAmount) {
    val words = budgetWords(); val fmt = budgetFormat()
    val capValue = row.cap
    val spent = fmt.money(row.spent); val cap = capValue?.let(fmt::money)
    BudgetMuted(words.text("budget.since", "date" to fmt.date(week)))
    if (cap == null) BudgetMuted(words.text("budget.noBudget"))
    if (row.partial) Text(words.text("budget.partial"))
    Row(verticalAlignment = androidx.compose.ui.Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(spent, Modifier.testTag("budget-spent"), fontSize = 34.sp)
        if (cap != null) BudgetMuted(words.text("budget.cap", "amount" to cap))
    }
    if (capValue != null && cap != null) {
        BudgetGauge(row.spent, maxOf(capValue.toDouble(), row.spent), words.text("budget.spentAgainst", "cap" to cap, "spent" to spent),
            if (row.spent > capValue) words.text("budget.spentTotal", "amount" to spent) else words.text("budget.capPercent", "amount" to cap),
            capValue.toDouble(), words.text("budget.capPercent", "amount" to cap), row.state == "over")
        if (!row.partial) {
            val delta = row.spent - capValue
            if (row.state == "over") {
                if (delta > 0 && fmt.money(delta) != "$0") Text(words.text("budget.beyond", "amount" to fmt.money(delta)))
            } else Text(words.text("budget.remaining", "amount" to fmt.money(maxOf(0.0, -delta))))
        }
        if (row.state == "over") BudgetNotice(words.text("budget.overSpend"), words.text("budget.overSpendDetail", "cap" to cap, "spent" to spent))
    }
}

/** A refused unit frame says nothing about its cap. Draw only the separately readable spend. */
@Composable
internal fun BudgetSpendSummary(spend: Spend, retry: () -> Unit) {
    val words = budgetWords(); val fmt = budgetFormat()
    val language = androidx.compose.ui.platform.LocalConfiguration.current.locales[0].language
    spend.weekStart?.let { BudgetMuted(words.text("budget.since", "date" to fmt.date(it))) }
    if (spend.amount != null) Text(fmt.money(spend.amount), Modifier.testTag("budget-spent"), fontSize = 34.sp)
    else if (spend.differentWeeks.isEmpty()) Text(words.text("budget.noSpend"))
    if (spend.differentWeeks.isNotEmpty()) BudgetNotice(null, words.text("budget.differentWeeks", "names" to
        agency.android.organization.state.teamNames(spend.differentWeeks.map { it.label }, language)))
    if (spend.unread.isNotEmpty()) {
        if (spend.amount != null) Text(words.text("budget.partial"))
        BudgetNotice(null, words.text("budget.unread", "names" to
            agency.android.organization.state.teamNames(spend.unread.map { it.label }, language)))
        TextButton(retry) { Text(words.text("retry")) }
    }
}
