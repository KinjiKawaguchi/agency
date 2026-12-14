package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.UnitStates
import agency.android.client.organization.state.agents
import agency.android.client.organization.state.people
import agency.android.organization.state.FlowReading
import agency.android.organization.state.readActivityRound
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import java.time.Clock
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

/**
 * What the teams have said of the member so far: each team's answer about its agents or people (which is where a team gives them its name) and the activity each team of the recent list
 * reported. A team that has not answered has no entry.
 */
internal data class NowReads(val agents: Map<String, UnitRead<List<AgentState>>> = emptyMap(), val flows: Map<String, FlowReading> = emptyMap())

/**
 * Reads the teams of the org for the member while the page is shown (and not while the app is in the background): each team's agents (an agent's page) or people (a person's page, the viewer's
 * own person being `viewer`), which say which teams name the member and by what name, every ten seconds; and the activity of the teams the recent list is read in ([recentTeamsOf]), from the
 * start of the window of recent activity. The reads of a team stop for good once the node refuses them, or says the sign-in ended; nothing outlives the page.
 */
@Composable
internal fun rememberNowReads(source: UnitStates?, chart: OrganizationChart, member: ChartMember, viewer: String?, reads: CoroutineContext, clock: Clock): NowReads {
    val org = chart.org
    var now by remember(source, org, member.id, viewer) { mutableStateOf(NowReads()) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val nameTeams = nameTeamsOf(chart, member)
    val activityTeams = recentTeamsOf(chart, member, namesOf(member, now.agents).keys).map { it.id }
    LaunchedEffect(source, org, member.id, viewer, lifecycle, nameTeams) {
        if (source == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            nameTeams.forEach { team ->
                launch {
                    while (isActive && now.agents[team] != UnitRead.Denied) {
                        val answer = withContext(reads) {
                            if (member.kind == ChartMemberKind.AGENT) source.agents(org, team) else source.people(org, team, viewer)
                        }
                        now = now.copy(agents = now.agents + (team to answer))
                        if (answer.isSignInEnd()) break
                        delay(10_000)
                    }
                }
            }
        }
    }
    LaunchedEffect(source, org, member.id, lifecycle, activityTeams) {
        if (source == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            activityTeams.forEach { team ->
                launch {
                    while (isActive && now.flows[team]?.stopped != true) {
                        val answer = readActivityRound(source, org, team, now.flows[team] ?: FlowReading(), reads, clock, RECENT_WINDOW)
                        now = now.copy(flows = now.flows + (team to answer))
                        if (answer.answer.isSignInEnd()) break
                        delay(if (answer.answer == UnitRead.Unavailable) 60_000 else 10_000)
                    }
                }
            }
        }
    }
    return now
}

private fun UnitRead<*>?.isSignInEnd() = this is UnitRead.Failed && reason == Failure.NOT_ADMITTED
