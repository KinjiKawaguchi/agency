package agency.android.organization.budget

import agency.android.client.text.shownLabel
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

@Composable
internal fun BudgetAllocation(split: Allocation, onUnit: (String) -> Unit) {
    val words = budgetWords(); val fmt = budgetFormat()
    val cap = split.budget.amount.cap
    val edge = if (cap != null && !split.budget.exceeded) words.text("budget.unitCap", "amount" to fmt.money(cap))
        else words.text("budget.givenTotal", "amount" to fmt.money(split.given))
    AllocationSummary(split)
    split.rows.forEach { row ->
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val narrow = maxWidth <= 520.dp
            Column {
                if (narrow) UnitBudgetLink(row.unit.id, row.unit.label, onUnit)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                    if (!narrow) Box(Modifier.weight(1f)) { UnitBudgetLink(row.unit.id, row.unit.label, onUnit) }
                    val amount = row.budget.amount.cap
                    Box(Modifier.weight(2f)) {
                        if (amount != null) BudgetGauge(amount.toDouble(), split.end, "${shownLabel(row.unit.label)}: ${fmt.money(amount)}")
                    }
                    Text(if (amount == null) words.text("budget.notSet") else fmt.money(amount), Modifier.widthIn(min = 60.dp))
                    Text(if (amount == null || cap == null) "" else if (cap == 0L) "—" else fmt.percent(amount.toDouble() / cap * 100), Modifier.width(48.dp))
                }
                HorizontalDivider()
            }
        }
    }
    if (cap != null || split.budget.given != null) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { BudgetMuted("$0"); BudgetMuted(edge) }
    if (split.budget.exceeded && cap != null) BudgetNotice(words.text("budget.overAllocation"),
        words.text("budget.overAllocationDetail", "given" to fmt.money(split.given), "cap" to fmt.money(cap)))
}

@Composable
private fun AllocationSummary(split: Allocation) {
    val words = budgetWords(); val fmt = budgetFormat(); val cap = split.budget.amount.cap
    if (cap == null) {
        Text(words.text(if (split.budget.given == null) "budget.allocationEmpty" else "budget.allocationUncapped"))
    } else {
        val text = words.text(if (split.budget.exceeded) "budget.allocationOver" else "budget.allocationWithin",
            "cap" to fmt.money(cap), "given" to fmt.money(split.given), "rest" to fmt.money(cap - split.given))
        Text(text)
        BudgetGauge(split.given.toDouble(), split.end, text,
            if (split.budget.exceeded) words.text("budget.givenTotal", "amount" to fmt.money(split.given)) else words.text("budget.unitCap", "amount" to fmt.money(cap)),
            cap.toDouble(), words.text("budget.unitCapPercent", "amount" to fmt.money(cap)), split.budget.exceeded)
    }
}

@Composable
internal fun UnitBudgetLink(id: String, label: String, onUnit: (String) -> Unit) {
    TextButton({ onUnit(id) }, Modifier.testTag("budget-unit-$id"), contentPadding = PaddingValues(0.dp)) { Text(shownLabel(label)) }
}
