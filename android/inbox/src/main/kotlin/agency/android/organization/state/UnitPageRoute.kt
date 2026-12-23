package agency.android.organization.state

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.UnitPageReads
import agency.android.organization.teamsUnder
import agency.android.organization.tasks.*
import agency.android.organization.budget.*
import agency.android.organization.goal.UnitGoalPanel
import agency.android.organization.goal.numbers.rememberNumberControls
import agency.android.organization.outcomes.*
import agency.android.organization.plugins.rememberPluginControls
import agency.android.organization.plugins.rememberPluginsReading
import agency.android.organization.plugins.rememberSpecsReading
import agency.android.client.organization.tasks.TasksRead
import agency.android.client.organization.state.*
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalConfiguration
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import java.time.Clock
import java.time.Instant
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

/**
 * No timer survives closing the page, backgrounding the app, or replacing the admitted session. `reads` is where the blocking reads run;
 * `clock` gives the time the first activity read starts from (an hour before it). `onChartStale` asks for the org chart again, when a change of a target may have been signed.
 * The page opens on the targets when `opensTargets`, and `onOpenBelow` asks for a unit below to be opened so.
 */
@Composable
internal fun UnitPageRoute(chart: OrganizationChart, unit: String, page: UnitPageReads, showBack: Boolean,
    reads: CoroutineContext = Dispatchers.IO, links: UnitTalkLinks? = null, clock: Clock = Clock.systemUTC(),
    tasksOf: String? = null, onOpenMember: ((String) -> Unit)? = null, onChartStale: () -> Unit = {},
    opensTargets: Boolean = false, onOpenBelow: (String) -> Unit = {}, onBack: () -> Unit) {
    val source = page.states
    val tasks = page.tasks
    val progress = page.progress
    val budgets = page.budgets
    val funding = page.funding
    val outcomes = page.outcomes
    val plugins = page.plugins
    var tab by remember(source, tasks, chart.org, unit) { mutableStateOf(if (tasksOf != null) "tasks" else if (opensTargets) "goal" else "state") }
    var attempt by remember(tasks, chart.org) { mutableIntStateOf(0) }
    val taskRead = rememberTasksReading(tasks, chart.org, tab == "tasks", attempt, reads)
    var budgetAttempt by remember(budgets, chart.org, unit) { mutableIntStateOf(0) }
    val budgetRead = rememberBudgetReadings(budgets, chart, unit, tab == "budget", budgetAttempt, reads, funding)
    var outcomesAttempt by remember(outcomes, chart.org) { mutableIntStateOf(0) }
    val outcomesRead = rememberOutcomesReading(outcomes, chart.org, outcomesAttempt, reads)
    val numberControls = rememberNumberControls(page.outcomeNumbers, chart.org, reads) { outcomesAttempt++ }
    val language = if (LocalConfiguration.current.locales[0].language == "ja") "ja" else "en"
    var pluginAttempt by remember(plugins, chart.org, unit) { mutableIntStateOf(0) }
    val pluginsRead = rememberPluginsReading(plugins, chart.org, unit, language, tab == "state" || tab == "goal", reads, pluginAttempt)
    val specsRead = rememberSpecsReading(page.pluginSpecs, chart.org, unit, tab == "state", pluginAttempt, reads)
    val pluginControls = rememberPluginControls(page, chart.org, unit, language, pluginsRead, specsRead, reads) { pluginAttempt++ }
    var addedKpis by remember(page.kpiAdds, chart.org) { mutableIntStateOf(0) }
    val targetControls = agency.android.organization.goal.rememberTargetControls(page.targets, chart.org, unit, tab == "goal", reads, addedKpis, onChartStale)
    val kpiAdds = agency.android.organization.goal.rememberKpiAddControls(page.kpiAdds, chart.org,
        tab == "goal" && targetControls?.hasNoKpi == true, reads) { addedKpis++ }
    val isTeam = chart.units.any { it.id == unit && it.team != null }
    val talkCustody = rememberTalkCustodyControls(page.talkCustody, chart.org, unit, isTeam, tab == "state", reads, onChartStale)
    // A page opened onto the tasks keeps that tab while the tasks are read, and leaves it as any tab that goes away if they turn out not to be shown.
    val tasksVisible = (taskRead is Reading.Complete && taskRead.value != TasksRead.Denied) || (tab == "tasks" && taskRead == Reading.Loading)
    val tabs = listOfNotNull("state", "tasks".takeIf { tasksVisible }, "budget".takeIf { budgetTabShown(chart, unit, budgetRead) }, "goal",
        "results".takeIf { outcomesTabShown(outcomesRead) })
    val selected = if (tab in tabs) tab else "state"
    // A tab that goes away is left for good: the page shows State and the reads that only that tab polls stop.
    LaunchedEffect(selected) { tab = selected }
    val teams = remember(chart, unit) { teamsUnder(chart, unit) }
    var agents by remember(source, chart.org, unit, teams) { mutableStateOf(emptyMap<String, UnitRead<List<AgentState>>>()) }
    var flows by remember(source, chart.org, unit, teams) { mutableStateOf(teams.associate { it.id to FlowReading() }) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, chart.org, unit, teams, lifecycle, selected) {
        if (selected != "state") return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            teams.forEach { team ->
                launch {
                    while (isActive && agents[team.id] != UnitRead.Denied) {
                        val answer = withContext(reads) { source.agents(chart.org, team.id) }
                        agents = agents + (team.id to answer)
                        if (answer is UnitRead.Failed && answer.reason == agency.android.client.node.Failure.NOT_ADMITTED) break
                        delay(10_000)
                    }
                }
                launch {
                    while (isActive && flows[team.id]?.stopped != true) {
                        val previous = flows.getValue(team.id)
                        val answer = readActivityRound(source, chart.org, team.id, previous, reads, clock)
                        flows = flows + (team.id to answer)
                        if (answer.answer is UnitRead.Failed && answer.answer.reason == agency.android.client.node.Failure.NOT_ADMITTED) break
                        delay(if (answer.answer == UnitRead.Unavailable) 60_000 else 10_000)
                    }
                }
            }
        }
    }
    UnitPageFrame(chart, unit, showBack, onBack, selected, tabs, { tab = it }, onOpenMember) {
        when (selected) {
            "tasks" -> UnitTasksPanel(chart, unit, taskRead, progress, reads, tasksOf) { attempt++ }
            "budget" -> UnitBudgetPanel(chart, unit, budgetRead, clock.instant()) { budgetAttempt++ }
            "goal" -> UnitGoalPanel(chart, unit, pluginsRead, outcomesRead, numberControls, targetControls, onOpenBelow = onOpenBelow, kpiAdds = kpiAdds)
            "results" -> UnitOutcomesPanel(chart, unit, outcomesRead) { outcomesAttempt++ }
            else -> UnitStatePanel(chart, unit, agents, flows, links, pluginsRead, pluginControls, talkCustody, onOpenMember)
        }
    }
}

/** One round of the activity read of a team: from the cursor of the earlier rounds, or from `window` before now at the first. */
internal suspend fun readActivityRound(source: UnitStates, org: String, team: String, previous: FlowReading,
    reads: CoroutineContext, clock: Clock, window: java.time.Duration = java.time.Duration.ofHours(1)): FlowReading {
    var reading = previous
    var cursor = (previous.answer as? UnitRead.Ready)?.value?.through?.let(::wireInstant)
        ?: previous.events.lastOrNull()?.at?.let(::wireInstant) ?: Instant.now(clock).minus(window)
    repeat(5) {
        val answer = withContext(reads) { source.activity(org, team, cursor.minusSeconds(1).toString()) }
        reading = reading.answered(answer)
        if (answer !is UnitRead.Ready || !answer.value.truncated) return reading
        val next = wireInstant(answer.value.through) ?: return reading
        if (next <= cursor) return reading
        cursor = next
    }
    return reading
}
