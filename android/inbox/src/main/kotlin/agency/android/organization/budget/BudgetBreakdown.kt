package agency.android.organization.budget

import agency.android.client.organization.OrganizationChart
import agency.android.organization.state.teamNames
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp

@Composable
internal fun BudgetBreakdown(chart: OrganizationChart, unit: String, readings: List<TeamSpend>, spend: Spend, onUnit: (String) -> Unit) {
    val words = budgetWords(); val fmt = budgetFormat(); val language = LocalConfiguration.current.locales[0].language
    if (spend.differentWeeks.isNotEmpty()) {
        BudgetNotice(null, words.text("budget.differentWeeks", "names" to teamNames(spend.differentWeeks.map { it.label }, language)))
        return
    }
    if (spend.unread.isNotEmpty()) {
        Text(words.text("budget.partial"))
        BudgetNotice(null, words.text("budget.unread", "names" to teamNames(spend.unread.map { it.label }, language)))
    }
    BudgetMuted(words.text("budget.breakdownHint"))
    breakdownOf(chart, unit, readings).forEach { row ->
        BoxWithConstraints {
            val narrow = maxWidth <= 520.dp
            Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) {
                    if (row.self) Text(words.text("budget.self")) else UnitBudgetLink(row.unit.id, row.unit.label, onUnit)
                }
                val amount = row.spend.amount; val total = spend.amount
                if (amount == null || total == null) Text(words.text("budget.noSpend"), Modifier.weight(2f))
                else {
                    Box(Modifier.weight(if (narrow) 1f else 2f)) {
                        BudgetGauge(amount, total, words.text("budget.share", "amount" to fmt.money(amount), "total" to fmt.money(total)))
                    }
                    Text(fmt.money(amount) + if (row.spend.unread.isNotEmpty()) "*" else "")
                    if (!narrow) Text(if (total > 0) fmt.percent(amount / total * 100) else "—", Modifier.width(48.dp))
                }
            }
        }
        HorizontalDivider()
    }
    spend.amount?.let { Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        BudgetMuted("$0"); BudgetMuted(words.text("budget.total", "amount" to fmt.money(it)))
    } }
}
