package agency.android.organization.budget

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.budget.*
import agency.android.client.text.shownLabel
import agency.android.organization.teamsUnder
import agency.android.organization.state.unitTime
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.net.URI

@Composable
internal fun BudgetSubscriptions(chart: OrganizationChart, unit: String, data: BudgetFunding, retry: () -> Unit) {
    val words = budgetWords()
    val origins = teamsUnder(chart, unit).mapNotNull { it.team?.node }.map(::budgetOrigin).toSet()
    val nodes = data.nodes.filter { budgetOrigin(it.origin) in origins }
    if (nodes.isEmpty()) Text(words.text("budget.unavailable"))
    nodes.forEach { node ->
        BudgetHeading(node.label)
        BudgetMuted(words.text(if (node.isHome) "budget.subscriptionsHint" else "budget.otherNodes"))
        when (val reading = node.reading) {
            FundingReading.NotShown -> BudgetNotice(null, words.text("budget.notShown"))
            FundingReading.NotOffered -> BudgetNotice(null, words.text("budget.notOffered"))
            FundingReading.Unreachable -> {
                BudgetNotice(null, words.text("budget.unavailable"))
                TextButton(retry) { Text(words.text("retry")) }
            }
            is FundingReading.Read -> {
                val sources = reading.sources.filter { it.kind == "subscription" }
                if (sources.isEmpty()) Text(words.text("budget.noSubscriptions"))
                sources.forEach { source -> BudgetSubscription(source, thresholdOf(data, node, source.id), sameAsOf(data, source)) }
            }
        }
    }
}

@Composable
private fun BudgetSubscription(source: FundingSource, threshold: Int?, same: List<Pair<String, String>>) {
    val words = budgetWords(); val fmt = budgetFormat()
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        HorizontalDivider()
        BudgetHeading(source.label)
        same.forEach { (source, node) -> BudgetMuted(words.text("budget.sameAs", "source" to shownLabel(source), "node" to shownLabel(node))) }
        val window = source.windows.find { it.name == "sevenDay" }
        if (window == null) Text(words.text("budget.noUsage")) else {
            val used = fmt.percent(window.utilization.toDouble())
            Text(words.text("budget.usedBefore") + used + words.text("budget.usedAfter"))
            val label = if (threshold == null) words.text("budget.usageLabel", "percent" to used)
                else words.text("budget.thresholdLabel", "used" to used, "threshold" to fmt.percent(threshold.toDouble()))
            BudgetGauge(window.utilization.toDouble(), 100.0, label, words.text("budget.allowance"), threshold?.toDouble(),
                threshold?.let { words.text("budget.threshold", "percent" to fmt.percent(it.toDouble())) }, true, "0%")
            val reset = words.text("budget.reset", "time" to unitTime(window.resetsAt, words))
            if (threshold != null && window.utilization > threshold) BudgetNotice(words.text("budget.overThreshold"), reset) else BudgetMuted(reset)
        }
    }
}
private fun budgetOrigin(value: String): String = runCatching { URI(value).let { "${it.scheme}://${it.rawAuthority}" } }.getOrDefault(value)
