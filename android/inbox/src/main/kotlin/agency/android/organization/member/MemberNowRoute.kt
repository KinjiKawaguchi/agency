package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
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

/** What the member's team has said of them so far: its answer about its agents and the activity it reported. */
internal data class NowReads(val agents: Map<String, UnitRead<List<AgentState>>> = emptyMap(), val flow: FlowReading = FlowReading())

/**
 * Reads the team of a member (the agents of an agent's team, the people of a person's, the viewer's own person being `viewer`) while the page is shown (and not while the app is in the background): its agents every 10 seconds, and its activity from the
 * start of the window of recent activity. The reads stop for good once the node refuses them, or says the sign-in ended; nothing outlives the page.
 */
@Composable
internal fun rememberNowReads(source: UnitStates?, org: String, member: ChartMember, viewer: String?, reads: CoroutineContext, clock: Clock): NowReads {
    val team = member.team
    var now by remember(source, org, member.id, team, viewer) { mutableStateOf(NowReads()) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, member.id, team, viewer, lifecycle) {
        if (source == null || team == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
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
            launch {
                while (isActive && !now.flow.stopped) {
                    val answer = readActivityRound(source, org, team, now.flow, reads, clock, RECENT_WINDOW)
                    now = now.copy(flow = answer)
                    if (answer.answer.isSignInEnd()) break
                    delay(if (answer.answer == UnitRead.Unavailable) 60_000 else 10_000)
                }
            }
        }
    }
    return now
}

private fun UnitRead<*>?.isSignInEnd() = this is UnitRead.Failed && reason == Failure.NOT_ADMITTED
