package agency.android.organization.budget

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.budget.*
import agency.android.client.node.NodeFailure
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
internal fun UnitBudgetPanel(chart: OrganizationChart, unit: String, read: BudgetSnapshot, retry: () -> Unit, onUnit: (String) -> Unit) {
    val words = budgetWords()
    ProvideTextStyle(MaterialTheme.typography.bodyMedium) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(24.dp)) {
        BudgetRegion("weekly", words.text("budget.weekly"), read.units, retry) { answer ->
            val row = answer.units.find { it.unit == unit }
            if (row == null) BudgetFailure("weekly", retry) else BudgetWeekly(answer.weekStart, row.amount)
        }
        if (read.units == BudgetLoad.Answer(BudgetRead.Denied)) BudgetRegion("weekly", words.text("budget.weekly"), read.spend, retry) { readings ->
            val spend = try { spendOf(readings) } catch (_: NodeFailure) { null }
            if (spend == null) BudgetFailure("weekly", retry) else BudgetSpendSummary(spend, retry)
        }
        if (chart.units.any { it.parent == unit }) BudgetRegion("allocation", words.text("budget.allocation"), read.units, retry) { answer ->
            val allocation = try { allocationOf(chart, unit, answer) } catch (_: NodeFailure) { null }
            if (allocation == null) BudgetFailure("allocation", retry) else BudgetAllocation(allocation, onUnit)
        }
        if (chart.units.any { it.parent == unit }) BudgetRegion("breakdown", words.text("budget.breakdown"), read.spend, retry) { readings ->
            val spend = try { spendOf(readings) } catch (_: NodeFailure) { null }
            if (spend == null) BudgetFailure("breakdown", retry) else BudgetBreakdown(chart, unit, readings, spend, onUnit)
        }
        val spend = (read.spend as? BudgetLoad.Answer)?.read as? BudgetRead.Ready
        val zero = spend?.value?.let { try { spendOf(it).amount == 0.0 } catch (_: NodeFailure) { false } } == true
        if (!zero) BudgetRegion("funding", words.text("budget.subscriptions"), read.funding, retry) { BudgetSubscriptions(chart, unit, it, retry) }
    }
    }
}

@Composable
private fun <T> BudgetRegion(id: String, heading: String, load: BudgetLoad<T>, retry: () -> Unit, content: @Composable (T) -> Unit) {
    if (load == BudgetLoad.Answer(BudgetRead.Denied)) return
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        BudgetHeading(heading)
        when (load) {
            BudgetLoad.Loading -> LinearProgressIndicator(Modifier.fillMaxWidth().testTag("budget-$id-loading"))
            is BudgetLoad.Answer -> when (val answer = load.read) {
                BudgetRead.Denied -> Unit
                is BudgetRead.Failed -> BudgetFailure(id, retry)
                is BudgetRead.Ready -> content(answer.value)
            }
        }
    }
}

@Composable
internal fun BudgetFailure(id: String, retry: () -> Unit) {
    val words = budgetWords()
    Text(words.text("readFailed"))
    TextButton(retry, Modifier.testTag("budget-$id-retry")) { Text(words.text("retry")) }
}
