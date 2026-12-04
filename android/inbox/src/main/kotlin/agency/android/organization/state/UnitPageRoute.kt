package agency.android.organization.state

import agency.android.client.organization.OrganizationChart
import agency.android.organization.teamsUnder
import agency.android.organization.tasks.*
import agency.android.client.organization.tasks.TasksRead
import agency.android.client.organization.state.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.*
import java.time.Instant

/** No timer survives closing the page, backgrounding the app, or replacing the admitted session. */
@Composable
internal fun UnitPageRoute(chart: OrganizationChart, unit: String, source: UnitStates, showBack: Boolean, onBack: () -> Unit,
    tasks: agency.android.client.organization.tasks.UnitTasks? = null) {
    var tab by remember(source, tasks, chart.org, unit) { mutableStateOf("state") }
    var attempt by remember(tasks, chart.org) { mutableIntStateOf(0) }
    val taskRead = rememberTasksReading(tasks, chart.org, tab == "tasks", attempt)
    val tasksVisible = taskRead is TasksReading.Answer && taskRead.read != TasksRead.Denied
    val selected = if (tasksVisible) tab else "state"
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
                        val answer = withContext(Dispatchers.IO) { source.agents(chart.org, team.id) }
                        agents = agents + (team.id to answer)
                        if (answer is UnitRead.Failed && answer.reason == agency.android.client.node.Failure.NOT_ADMITTED) break
                        delay(10_000)
                    }
                }
                launch {
                    while (isActive && flows[team.id]?.stopped != true) {
                        val previous = flows.getValue(team.id)
                        val answer = readActivityRound(source, chart.org, team.id, previous)
                        flows = flows + (team.id to answer)
                        if (answer.answer is UnitRead.Failed && answer.answer.reason == agency.android.client.node.Failure.NOT_ADMITTED) break
                        delay(if (answer.answer == UnitRead.Unavailable) 60_000 else 10_000)
                    }
                }
            }
        }
    }
    UnitPageFrame(chart, unit, showBack, onBack, selected, tasksVisible, { tab = it }) {
        if (selected == "tasks") UnitTasksPanel(chart, unit, taskRead) { attempt++ }
        else UnitStatePanel(chart, unit, agents, flows)
    }
}

private suspend fun readActivityRound(source: UnitStates, org: String, team: String, previous: FlowReading): FlowReading {
    var reading = previous
    var cursor = (previous.answer as? UnitRead.Ready)?.value?.through?.let(::wireInstant)
        ?: previous.events.lastOrNull()?.at?.let(::wireInstant) ?: Instant.now().minusSeconds(3600)
    repeat(5) {
        val answer = withContext(Dispatchers.IO) { source.activity(org, team, cursor.minusSeconds(1).toString()) }
        reading = reading.answered(answer)
        if (answer !is UnitRead.Ready || !answer.value.truncated) return reading
        val next = wireInstant(answer.value.through) ?: return reading
        if (next <= cursor) return reading
        cursor = next
    }
    return reading
}
