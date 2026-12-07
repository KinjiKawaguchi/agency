package agency.android.organization.budget

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.budget.BudgetRead
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/** How the unit shares its budget with the units directly below: each child's budget within the unit's frame. */
@Composable
internal fun AllocationSection(chart: OrganizationChart, unit: String, reading: UnitsReading, ui: BudgetUi) =
    BudgetSection(ui.words.text("budget.allocation"), "budget-allocation") {
        val answer = (reading as? Reading.Complete)?.value
        when {
            reading == Reading.Loading -> BudgetLoading()
            answer is BudgetRead.Ready -> allocationOf(chart, unit, answer.answer)?.let { AllocationView(it, ui) } ?: BudgetFailed(ui)
            else -> BudgetFailed(ui)
        }
    }

@Composable
private fun AllocationView(split: Allocation, ui: BudgetUi) {
    val (words, format) = ui
    val cap = split.budget.capUsd
    val exceeded = split.budget.exceeded
    val given = format.money(split.given)
    val edge = if (cap != null && !exceeded) words.text("budget.unitCap", "amount" to format.money(cap))
        else words.text("budget.givenTotal", "amount" to given)
    if (cap == null) Text(words.text(if (split.budget.givenUsd == null) "budget.allocationEmpty" else "budget.allocationUncapped"))
    else {
        val capText = format.money(cap)
        val label = if (exceeded) words.text("budget.allocationOver", "cap" to capText, "given" to given)
            else words.text("budget.allocationWithin", "cap" to capText, "given" to given, "rest" to format.money(cap - split.given))
        Text(label)
        BudgetGauge(label, split.given.toDouble(), split.end.toDouble(), "$0",
            if (exceeded) words.text("budget.givenTotal", "amount" to given) else words.text("budget.unitCap", "amount" to capText),
            GaugeLimit(cap.toDouble(), words.text("budget.unitCapPercent", "amount" to capText), exceeded))
    }
    split.rows.forEach { (child, budget) ->
        val childCap = budget.capUsd
        val label = shownLabel(child.label)
        SplitRow(label, Modifier.testTag("budget-allocation-${child.id}"),
            share = if (childCap == null || cap == null) null else if (cap == 0L) "—" else format.percent(childCap * 100.0 / cap)) {
            if (childCap == null) {
                BudgetGauge("$label: ${words.text("budget.notSet")}", 0.0, 1.0, modifier = Modifier.weight(1f))
                Text(words.text("budget.notSet"), Modifier.width(AMOUNT_WIDTH), textAlign = TextAlign.End)
            } else {
                BudgetGauge("$label: ${format.money(childCap)}", childCap.toDouble(), split.end.toDouble(), modifier = Modifier.weight(1f))
                Text(format.money(childCap), Modifier.width(AMOUNT_WIDTH), textAlign = TextAlign.End)
            }
        }
    }
    if (cap != null || split.budget.givenUsd != null) RowsScale("$0", edge)
    if (exceeded && cap != null) Notice(Modifier.testTag("budget-over-allocation")) {
        Text(words.text("budget.overAllocation"), fontWeight = FontWeight.Bold)
        Text(words.text("budget.overAllocationDetail", "given" to given, "cap" to format.money(cap)))
    }
}

/** What each child's subtree spent, against what the whole unit spent; nothing when the teams answered for different weeks. */
@Composable
internal fun BreakdownSection(chart: OrganizationChart, unit: String, readings: List<TeamReading>, ui: BudgetUi) {
    val rows = breakdownOf(chart, unit, readings)
    val total = spendOf(readings)
    if (rows.isEmpty() || total.differentWeeks != null) return
    val (words, format) = ui
    BudgetSection(words.text("budget.breakdown"), "budget-breakdown") {
        Muted(words.text("budget.breakdownHint"))
        rows.forEach { row ->
            val amount = row.spend.amount
            val whole = total.amount
            val label = if (row.self) words.text("budget.self") else shownLabel(row.unit.label)
            SplitRow(label, Modifier.testTag("budget-breakdown-${row.unit.id}"),
                share = if (amount == null || whole == null) null else if (whole > 0) format.percent(amount / whole * 100) else "—") {
                if (amount == null || whole == null) Box(Modifier.weight(1f)) { Muted(words.text("budget.noSpend")) }
                else {
                    BudgetGauge(words.text("budget.share", "amount" to format.wholeMoney(amount), "total" to format.wholeMoney(whole)),
                        amount, whole, modifier = Modifier.weight(1f))
                    Text(format.wholeMoney(amount) + if (row.spend.unread.isNotEmpty()) "*" else "", Modifier.width(AMOUNT_WIDTH),
                        textAlign = TextAlign.End)
                }
            }
        }
        total.amount?.let { RowsScale("$0", words.text("budget.total", "amount" to format.wholeMoney(it))) }
    }
}

/** A child's name over its bar, its amount and its share at the right. */
@Composable
private fun SplitRow(label: String, modifier: Modifier, share: String?, bar: @Composable RowScope.() -> Unit) =
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label, style = MaterialTheme.typography.bodyMedium)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(ROW_GAP)) {
            bar()
            Text(share.orEmpty(), Modifier.width(SHARE_WIDTH), color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.End)
        }
    }

// The amount and share columns are as wide in every row, so that the bars share one frame and the scale under them.
private val AMOUNT_WIDTH = 64.dp
private val SHARE_WIDTH = 40.dp
private val ROW_GAP = 12.dp

/** The words under the bars' ends, as wide as the bars. */
@Composable
private fun RowsScale(start: String, end: String) = Row(horizontalArrangement = Arrangement.spacedBy(ROW_GAP)) {
    Box(Modifier.weight(1f)) { GaugeScale(start, end) }
    Spacer(Modifier.width(AMOUNT_WIDTH + ROW_GAP + SHARE_WIDTH))
}
