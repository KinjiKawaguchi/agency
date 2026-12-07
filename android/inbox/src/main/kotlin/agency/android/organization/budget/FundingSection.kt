package agency.android.organization.budget

import agency.android.client.organization.ChartUnit
import agency.android.client.organization.budget.*
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.Instant

/** The subscriptions of the nodes the unit's teams run on, by node and the home node first, as the web's `Subscriptions`. */
@Composable
internal fun SubscriptionsSection(teams: List<ChartUnit>, reading: FundingReading, now: Instant, ui: BudgetUi) =
    BudgetSection(ui.words.text("budget.subscriptions"), "budget-subscriptions") {
        val answer = (reading as? Reading.Complete)?.value
        when {
            reading == Reading.Loading -> BudgetLoading()
            answer is BudgetRead.Ready -> {
                val nodes = nodesFor(answer.answer, teams)
                if (nodes.isEmpty()) Text(ui.words.text("budget.unavailable"))
                nodes.forEach { FundingNode(it, answer.answer, now, ui) }
            }
            else -> BudgetFailed(ui)
        }
    }

/** One node and what its funding says: the home node's sources with the line to watch, another's usage and reset only, or why none. */
@Composable
private fun FundingNode(node: NodeFunding, funding: BudgetFunding, now: Instant, ui: BudgetUi) {
    val words = ui.words
    val status = when {
        node.isHome -> "budget.home"
        node.state is NodeFundingState.Read -> "budget.readableLess"
        node.state == NodeFundingState.Unreachable -> "budget.unreadable"
        node.state == NodeFundingState.NotShown -> "budget.notShared"
        else -> "budget.notSupported"
    }
    Column(Modifier.fillMaxWidth().testTag("budget-node-${node.label}"), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(if (node.isHome) words.text("budget.thisNode") else shownLabel(node.label), fontWeight = FontWeight.Bold)
            Muted(words.text(status))
        }
        when (val state = node.state) {
            is NodeFundingState.Read -> Sources(node, state, funding, now, ui)
            NodeFundingState.Unreachable -> Notice(Modifier.testTag("budget-node-unreachable")) {
                Text(words.text("budget.couldNotRead"))
                TextButton(ui.onRetry, Modifier.testTag("budget-retry")) { Text(words.text("retry")) }
            }
            NodeFundingState.NotShown -> Muted(words.text("budget.notShown"))
            is NodeFundingState.NotOffered -> Muted(words.text("budget.cannotShare", "release" to shownLabel(state.release)))
        }
    }
}

/** Subscriptions only, and of each only its weekly window; another node's reset has no time left said, its clock not ours. */
@Composable
private fun Sources(node: NodeFunding, state: NodeFundingState.Read, funding: BudgetFunding, now: Instant, ui: BudgetUi) {
    val sources = state.sources.filter { it.kind == FundingKind.SUBSCRIPTION }
    if (sources.isEmpty()) return Muted(ui.words.text("budget.noSubscriptions"))
    sources.forEach { source ->
        SubscriptionCard(source, source.windows.filter { it.name == WindowName.SEVEN_DAY }, now, thresholdOf(funding, node, source.id),
            sameAsOf(funding, source), isOtherNode = !node.isHome, ui)
    }
}
