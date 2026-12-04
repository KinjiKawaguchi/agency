package agency.android.organization.budget

import agency.android.client.node.*
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.budget.*
import agency.android.organization.teamsUnder
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.*

internal sealed interface BudgetLoad<out T> {
    data object Loading : BudgetLoad<Nothing>
    data class Answer<T>(val read: BudgetRead<T>) : BudgetLoad<T>
}
internal data class BudgetSnapshot(
    val units: BudgetLoad<UnitBudgets> = BudgetLoad.Loading,
    val spend: BudgetLoad<List<TeamSpend>> = BudgetLoad.Loading,
    val funding: BudgetLoad<BudgetFunding> = BudgetLoad.Loading,
) {
    val visible: Boolean get() = listOf(units, spend, funding).any { it != BudgetLoad.Answer(BudgetRead.Denied) }
}

@Composable
internal fun rememberBudgetReading(source: UnitBudgetReads?, chart: OrganizationChart, unit: String,
    selected: Boolean, attempt: Int): BudgetSnapshot {
    val teams = remember(chart, unit) { teamsUnder(chart, unit) }
    val units = rememberBudgetPart(source, chart.org, selected, attempt) { source!!.units(chart.org) }
    val spend = rememberBudgetPart(source, chart.org to teams, selected, attempt) {
        // No teams is structural absence, scoped to this chart; it never says their spend is zero.
        if (teams.isEmpty()) BudgetRead.Denied else coroutineScope {
            val readings = teams.map { team -> async { TeamSpend(team, withContext(Dispatchers.IO) { source!!.team(chart.org, team.id) }) } }.awaitAll()
            when {
                readings.any { it.reading == BudgetRead.Denied } -> BudgetRead.Denied
                readings.none { it.reading is BudgetRead.Ready } -> (readings.first().reading as BudgetRead.Failed)
                else -> BudgetRead.Ready(readings)
            }
        }
    }
    val funding = rememberBudgetPart(source, chart.org, selected, attempt) { source!!.funding(chart.org) }
    return BudgetSnapshot(units, spend, funding)
}

/** Each region gets one access read. Refusals stop its loop; only the selected tab refreshes. */
@Composable
private fun <T> rememberBudgetPart(source: UnitBudgetReads?, scope: Any, selected: Boolean, attempt: Int,
    read: suspend () -> BudgetRead<T>): BudgetLoad<T> {
    var value by remember(source, scope) { mutableStateOf<BudgetLoad<T>>(if (source == null)
        BudgetLoad.Answer(BudgetRead.Denied) else BudgetLoad.Loading) }
    val visible by rememberUpdatedState(selected)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, scope, lifecycle, attempt) {
        if (source == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (value == BudgetLoad.Answer(BudgetRead.Denied)) return@repeatOnLifecycle
            var first = true
            while (isActive) {
                if (first || visible) {
                    val answer = withContext(Dispatchers.IO) {
                        try { read() } catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }
                    }
                    value = BudgetLoad.Answer(answer)
                    if (answer == BudgetRead.Denied || answer == BudgetRead.Failed(Failure.NOT_ADMITTED)) break
                }
                first = false
                delay(30_000)
            }
        }
    }
    return value
}
