package agency.android.organization.budget

import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.client.reading.*
import agency.android.organization.teamsUnder
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*
import agency.android.client.node.Failure as NodeFailureKind

/** What the teams of a unit answered: refused as a whole when any team is, else each team's answer or failure. */
internal sealed interface TeamSpend {
    data object Refused : TeamSpend
    data class Read(val teams: List<PartRead<ChartUnit, TeamBudget>>) : TeamSpend
}

internal typealias SpendReading = Reading<TeamSpend, ChartUnit>
internal typealias UnitsReading = Reading<BudgetRead<UnitBudgets>, Nothing>

/** The tab's two reads. Each is the node's word on its own: one refused or failed leaves the other as it is. */
internal data class BudgetReadings(val spend: SpendReading, val units: UnitsReading)

private const val POLL_MILLIS = 30_000L

/**
 * Both reads start with the page, so the tab is there only where the node gives a part of it; only the open tab reads
 * again. A refusal or a sign-in that ended stops that read for this page.
 */
@Composable
internal fun rememberBudgetReadings(source: BudgetReads?, chart: OrganizationChart, unit: String, selected: Boolean, attempt: Int,
    reads: CoroutineContext = Dispatchers.IO): BudgetReadings {
    val teams = remember(chart, unit) { teamsUnder(chart, unit) }
    var spend by remember(source, chart, unit) { mutableStateOf<SpendReading>(
        if (source == null || teams.isEmpty()) Reading.Complete(TeamSpend.Refused) else Reading.Loading) }
    var units by remember(source, chart.org) { mutableStateOf<UnitsReading>(
        if (source == null) Reading.Complete(BudgetRead.Denied) else Reading.Loading) }
    val visible by rememberUpdatedState(selected)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, chart, unit, lifecycle, attempt) {
        if (source == null || teams.isEmpty()) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if ((spend as? Reading.Complete)?.value == TeamSpend.Refused) return@repeatOnLifecycle
            polled({ visible }) {
                val answers = coroutineScope { teams.map { team -> async(reads) { team to source.team(chart.org, team.id) } }.awaitAll() }
                spend = spendReadingOf(answers)
                answers.any { (_, answer) -> answer == BudgetRead.Denied || answer == BudgetRead.Failed(NodeFailureKind.NOT_ADMITTED) }
            }
        }
    }
    LaunchedEffect(source, chart.org, lifecycle, attempt) {
        if (source == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if ((units as? Reading.Complete)?.value == BudgetRead.Denied) return@repeatOnLifecycle
            polled({ visible }) {
                val answer = withContext(reads) { source.units(chart.org) }
                units = Reading.Complete(answer)
                answer == BudgetRead.Denied || answer == BudgetRead.Failed(NodeFailureKind.NOT_ADMITTED)
            }
        }
    }
    return BudgetReadings(spend, units)
}

/** The first read always, then every 30 seconds while the tab is open, until a read says it ends the reads. */
private suspend fun polled(visible: () -> Boolean, readEnds: suspend () -> Boolean) {
    var first = true
    while (currentCoroutineContext().isActive) {
        if ((first || visible()) && readEnds()) return
        first = false
        delay(POLL_MILLIS)
    }
}

/** One team refused is the spend refused, as on the web; otherwise each team is read or failed on its own. */
internal fun spendReadingOf(answers: List<Pair<ChartUnit, BudgetRead<TeamBudget>>>): SpendReading {
    if (answers.any { it.second == BudgetRead.Denied }) return Reading.Complete(TeamSpend.Refused)
    val parts = answers.map { (team, answer) ->
        team to if (answer is BudgetRead.Ready) Reading.Complete(answer.answer)
            else Reading.Unreadable(listOf(Failure<Nothing>((answer as BudgetRead.Failed).reason.name)))
    }
    return readingOfParts(parts).map { TeamSpend.Read(it) }
}

/** Every team of the read in the unit's order (`teams`), with no answer for one that failed. */
internal fun teamReadingsOf(reading: SpendReading, teams: List<ChartUnit>): List<TeamReading>? {
    val read = when (reading) {
        is Reading.Complete -> reading.value as? TeamSpend.Read
        is Reading.Partial -> reading.readSoFar as? TeamSpend.Read
        else -> null
    } ?: return null
    val answers = read.teams.associate { it.part.id to it.value }
    return teams.map { TeamReading(it, answers[it.id]) }
}
