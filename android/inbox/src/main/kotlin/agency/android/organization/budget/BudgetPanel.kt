package agency.android.organization.budget

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.budget.BudgetRead
import agency.android.client.reading.Reading
import agency.android.inbox.LocalInboxWarningColor
import agency.android.organization.OrganizationWords
import agency.android.organization.teamsUnder
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import java.time.Instant

/** The words, the formats and the retry every part of the tab shares. */
internal data class BudgetUi(val words: OrganizationWords, val format: BudgetFormat, val onRetry: () -> Unit)

/** Only a node that says no hides the tab: a part that is still read or failed keeps it, so that it can say what is the matter. */
internal fun budgetTabShown(chart: OrganizationChart, unit: String, readings: BudgetReadings): Boolean =
    !spendRefused(readings.spend) || (chart.units.any { it.parent == unit } && !unitsRefused(readings.units)) || !fundingRefused(readings.funding)

private fun spendRefused(reading: SpendReading) = (reading as? Reading.Complete)?.value == TeamSpend.Refused
private fun unitsRefused(reading: UnitsReading) = (reading as? Reading.Complete)?.value == BudgetRead.Denied
private fun fundingRefused(reading: FundingReading) = (reading as? Reading.Complete)?.value == BudgetRead.Denied

/** Each part has its own loading, failure and quiet refusal; a refused part is left out and the others stay. */
@Composable
internal fun UnitBudgetPanel(chart: OrganizationChart, unit: String, readings: BudgetReadings, now: Instant = Instant.now(), onRetry: () -> Unit) {
    val locale = LocalConfiguration.current.locales[0]
    val ui = BudgetUi(OrganizationWords.forLanguage(locale.language), remember(locale) { BudgetFormat(locale) }, onRetry)
    val teams = remember(chart, unit) { teamsUnder(chart, unit) }
    Column(Modifier.testTag("budget-panel"), verticalArrangement = Arrangement.spacedBy(28.dp)) {
        if (!spendRefused(readings.spend)) WeeklySection(unit, teams, readings, ui)
        if (chart.units.any { it.parent == unit } && !unitsRefused(readings.units)) AllocationSection(chart, unit, readings.units, ui)
        val spent = teamReadingsOf(readings.spend, teams)
        spent?.let { BreakdownSection(chart, unit, it, ui) }
        // A unit that is known to have spent nothing this week has no subscriptions to weigh it against, as on the web.
        val spentNothing = spent?.let { spendOf(it).amount } == 0.0
        if (!fundingRefused(readings.funding) && !spentNothing) SubscriptionsSection(teams, readings.funding, now, ui)
    }
}

@Composable
internal fun BudgetSection(title: String, tag: String, content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.fillMaxWidth().testTag(tag), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(title, style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
        content()
    }

@Composable
internal fun Muted(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)

/** A line that asks to be read: a rule in the warning colour at its left, as the web's `budget-notice`. */
@Composable
internal fun Notice(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val rule = LocalInboxWarningColor.current
    Column(modifier.fillMaxWidth().drawBehind { drawLine(rule, Offset.Zero, Offset(0f, size.height), 3.dp.toPx()) }
        .padding(start = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp), content = content)
}

/** Places for what the node has not answered yet, with no number in them. */
@Composable
internal fun BudgetLoading() = Column(Modifier.testTag("budget-loading"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    listOf(0.35f, 0.6f).forEach {
        Box(Modifier.fillMaxWidth(it).height(14.dp).background(MaterialTheme.colorScheme.surfaceVariant, MaterialTheme.shapes.extraSmall))
    }
}

@Composable
internal fun BudgetFailed(ui: BudgetUi) = Column(Modifier.testTag("budget-failed")) {
    Text(ui.words.text("budget.couldNotRead"))
    TextButton(ui.onRetry, Modifier.testTag("budget-retry")) { Text(ui.words.text("retry")) }
}
