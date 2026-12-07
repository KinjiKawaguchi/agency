package agency.android.organization.budget

import agency.android.client.organization.budget.*
import agency.android.client.organization.state.wireInstant
import agency.android.client.text.shownLabel
import agency.android.inbox.LocalInboxWarningColor
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.Instant

/**
 * A subscription, as the web's `SubscriptionCard`: its name and kind, one bar for each window it is given, with a line where
 * the home node says to watch, and the facts of each window under its bar. It draws no number the node did not give.
 */
@Composable
internal fun SubscriptionCard(source: FundingSource, windows: List<UsageWindow>, now: Instant, threshold: Int?,
    same: List<SameSubscription>, isOtherNode: Boolean, ui: BudgetUi) {
    val words = ui.words
    Column(Modifier.fillMaxWidth().border(1.dp, MaterialTheme.colorScheme.outlineVariant, MaterialTheme.shapes.small)
        .padding(14.dp).testTag("budget-source-${source.id}"), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(shownLabel(source.label), fontWeight = FontWeight.Bold)
            Muted(words.text(if (source.kind == FundingKind.SUBSCRIPTION) "costs.kind.subscription" else "costs.kind.apiKey"))
        }
        if (windows.isEmpty()) Muted(words.text("costs.unknownUsage"))
        windows.forEach { WindowBlock(it, now, threshold, isOtherNode, ui) }
        same.forEach { one ->
            val text = words.text("funding.same", "source" to shownLabel(one.source), "node" to shownLabel(one.node))
            Muted(text, Modifier.testTag("budget-same").semantics { contentDescription = "$text. ${words.text("funding.sameTitle")}" })
        }
    }
}

@Composable
private fun WindowBlock(window: UsageWindow, now: Instant, threshold: Int?, isOtherNode: Boolean, ui: BudgetUi) {
    val (words, format) = ui
    val used = format.percent(window.utilization)
    val name = words.text(if (window.name == WindowName.SEVEN_DAY) "costs.window.sevenDay" else "costs.window.fiveHour")
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(name, fontWeight = FontWeight.Bold)
            Text(used)
        }
        val label = if (threshold == null) words.text("budget.usageLabel", "percent" to used)
            else words.text("budget.thresholdLabel", "used" to used, "threshold" to format.percent(threshold))
        BudgetGauge(label, window.utilization.toDouble(), 100.0, "0%", words.text("budget.allowance"),
            threshold?.let { GaugeLimit(it.toDouble(), words.text("budget.threshold", "percent" to format.percent(it)), caution = true) })
        if (isReset(window, now)) Muted(words.text("costs.stale", "window" to name))
        else {
            paceOf(window, threshold, now)?.let { PaceText(it, ui) }
            val resets = wireInstant(window.resetsAt)!!
            Muted(if (isOtherNode) words.text("funding.resets", "when" to format.dateTime(resets))
                else words.text("funding.resetsIn", "when" to format.dateTime(resets), "left" to format.remaining(resets, now)))
        }
    }
}

/** The pace in the node's words; a time it is reached or past the line is told in the warning colour. */
@Composable
private fun PaceText(pace: Pace, ui: BudgetUi) {
    val (words, format) = ui
    val (text, title, warns) = when (pace) {
        is Pace.Over -> Triple(words.text("funding.over", "percent" to format.percent(pace.threshold)), null, true)
        is Pace.Reaches -> Triple(words.text("funding.reachesThreshold", "percent" to format.percent(pace.threshold),
            "time" to format.dateTime(pace.at)), words.text("funding.reachesThresholdTitle"), true)
        is Pace.Full -> Triple(words.text("funding.reachesThreshold", "percent" to format.percent(100),
            "time" to format.dateTime(Instant.parse(pace.at))), words.text("funding.limitTitle"), true)
        is Pace.Expected -> Triple(words.text("funding.expected", "percent" to format.percent(pace.percent)), words.text("funding.expectedTitle"), false)
        Pace.NoPace -> Triple(words.text("funding.noPace"), words.text("funding.noPaceTitle"), false)
    }
    Text(text, Modifier.testTag("budget-pace").semantics { if (title != null) contentDescription = "$title: $text" },
        color = if (warns) LocalInboxWarningColor.current else MaterialTheme.colorScheme.onSurfaceVariant,
        style = MaterialTheme.typography.bodyMedium)
}
