package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.UnitStates
import agency.android.client.organization.state.waiting
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

private const val WAITING_INTERVAL_MS = 30_000L
private const val WAITING_PARALLEL = 4

/**
 * Reads how many requests wait for the viewer in each of `teams`, once when the page opens and every 30 seconds while it is shown (not in the background), four
 * teams at a time. A team the node refuses is not asked again, and the reads stop for good once the node says the sign-in ended (the page showing again after
 * the background does not ask again); nothing outlives the page.
 */
@Composable
internal fun rememberWaitingReads(source: UnitStates?, org: String, teams: List<String>, reads: CoroutineContext): Map<String, UnitRead<Int>> {
    var answers by remember(source, org, teams) { mutableStateOf(emptyMap<String, UnitRead<Int>>()) }
    var isEnded by remember(source, org, teams) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, teams, lifecycle) {
        if (source == null || teams.isEmpty()) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (isActive && !isEnded) {
                val round = teams.filter { answers[it] != UnitRead.Denied }.chunked(WAITING_PARALLEL).flatMap { chunk ->
                    coroutineScope { chunk.map { team -> async { team to withContext(reads) { source.waiting(org, team) } } }.awaitAll() }
                }
                answers = answers + round
                if (round.any { (_, answer) -> answer is UnitRead.Failed && answer.reason == Failure.NOT_ADMITTED }) isEnded = true else delay(WAITING_INTERVAL_MS)
            }
        }
    }
    return answers
}
