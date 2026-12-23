package agency.android.organization.state

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.custody.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

/** How often what waits for the root key is read again while the tab is open: a change the owner signs elsewhere leaves the card in about this long. */
private const val HELD_READ_MS = 15_000L

/**
 * The card's state: the node's answer about what waits (none until it has answered), the change that waits, the answer to the last request, and whether one is under way. [held] is the
 * one just asked for until a read made after it was taken has answered.
 */
internal class TalkCustodyControls(val read: TalkCustodyRead?, val held: HeldTalkCustody?, val outcome: OrgChangeWrite?, val isWorking: Boolean,
    val onSet: (Boolean) -> Unit, val onRetry: () -> Unit)

/**
 * The owner's say in who may write to the team of [unit], read while the tab is shown and again every [HELD_READ_MS] while the page is in front. None without a source (a guest, or a node
 * without `talkCustodyChanges`), for a unit that is no team, for an org this node does not hold the root key of, and once the node says no. `onChartStale` reads the org chart again when
 * the setting it shows may have changed: a change that stopped waiting (signed, refused or lapsed), and one the root key signed at once.
 */
@Composable
internal fun rememberTalkCustodyControls(source: TeamTalkCustody?, org: String, unit: String, isTeam: Boolean, isShown: Boolean, reads: CoroutineContext,
    onChartStale: () -> Unit): TalkCustodyControls? {
    if (source == null || !isTeam || !source.isOffered(org)) return null
    val scope = rememberCoroutineScope()
    var read by remember(source, org, unit) { mutableStateOf<TalkCustodyRead?>(null) }
    var receipt by remember(source, org, unit) { mutableStateOf<HeldTalkCustody?>(null) }
    var outcome by remember(source, org, unit) { mutableStateOf<OrgChangeWrite?>(null) }
    var isWorking by remember(source, org, unit) { mutableStateOf(false) }
    var attempt by remember(source, org, unit) { mutableIntStateOf(0) }
    val stale by rememberUpdatedState(onChartStale)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, unit, isShown, attempt, lifecycle) {
        if (!isShown) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (read != TalkCustodyRead.Denied) {
                val answer = withContext(reads) { source.read(org, unit) }
                val waited = receipt ?: (read as? TalkCustodyRead.Ready)?.held
                // A read that fails after one that answered keeps what was answered.
                read = if (answer is TalkCustodyRead.Failed && read is TalkCustodyRead.Ready) read else answer
                if (answer is TalkCustodyRead.Ready) {
                    receipt = null
                    if (waited != null && answer.held == null) stale()
                }
                delay(HELD_READ_MS)
            }
        }
    }
    if (read == TalkCustodyRead.Denied) return null
    val send = { letsBrowsers: Boolean ->
        if (!isWorking) {
            isWorking = true
            outcome = null
            scope.launch {
                val answer = withContext(reads) { source.set(org, unit, letsBrowsers) }
                outcome = answer
                isWorking = false
                if (answer is OrgChangeWrite.Held) receipt = HeldTalkCustody("received", letsBrowsers)
                if (answer is OrgChangeWrite.Changed) stale()
                attempt++
            }
        }
    }
    return TalkCustodyControls(read, receipt ?: (read as? TalkCustodyRead.Ready)?.held, outcome, isWorking, send) { attempt++ }
}
