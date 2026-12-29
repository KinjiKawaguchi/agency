package agency.android.settings.members

import agency.android.client.organization.claims.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** How long between two reads of the claims while the node has its prompt up. */
internal const val PROMPT_POLL_MILLIS = 2_000L

/** How the owner's answer to a waiting claim came out, where the claim is still listed: it waits for the root key's signature, or it was not sent or taken. An answer that did not come is neither. */
enum class ClaimOutcome { HELD, FAILED }

/**
 * What the screen holds of the claims: who waits (`null` until the node has answered), the claims an answer is being sent for, how the last answer to each came out, and what the owner can ask.
 */
class SeatClaimsState(
    val waiting: ClaimsRead?, val sending: Set<String>, val outcomes: Map<String, ClaimOutcome>,
    val confirm: (WaitingClaim) -> Unit, val reject: (WaitingClaim) -> Unit, val retry: () -> Unit,
    /** Blocking work is moved off the screen's thread by the callee. */
    val makeLink: suspend (org: String, seat: String, email: String) -> ClaimWrite<ClaimLink>,
)

/** The claims as the node answers them. Two reads can be out at once, the poll's and the one that an answer or a return to the app starts. */
private class LatestClaims(private val claims: SeatClaims, private val io: CoroutineContext) {
    private var started = 0

    /** The node's answer, or `null` where another read was started meanwhile: an older answer never replaces a newer one. */
    suspend fun read(): ClaimsRead? {
        val mine = ++started
        val came = withContext(io) { claims.waiting() }
        return came.takeIf { mine == started }
    }
}

/**
 * The claims of one admission's node. [onChanged] is told after each answer the owner sends, whatever came of it, since the org's seats and held changes may no longer be what was read.
 * [people] is what was last read of them: once it is read again, a held confirmation is what it lists, and an answer kept here says so no longer.
 */
@Composable
fun rememberSeatClaims(session: Any, claims: SeatClaims, onChanged: () -> Unit, io: CoroutineContext = Dispatchers.IO, people: Any? = null): SeatClaimsState {
    var attempt by remember(session) { mutableIntStateOf(0) }
    var waiting by remember(session) { mutableStateOf<ClaimsRead?>(null) }
    var sending by remember(session) { mutableStateOf(emptySet<String>()) }
    var outcomes by remember(session) { mutableStateOf(emptyMap<String, ClaimOutcome>()) }
    val scope = rememberCoroutineScope()
    val latest = remember(session) { LatestClaims(claims, io) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    // Read when the settings are shown and again when the app returns to them, as the people are: someone may have opened a link meanwhile.
    LaunchedEffect(session, attempt) { lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { latest.read()?.let { waiting = it } } }
    LaunchedEffect(session, people) { outcomes = outcomes.filterValues { it != ClaimOutcome.HELD } }
    // While the node has its prompt up, what is done there is read: a failed read leaves what is shown, and a claim that is gone may have made a member.
    val isAsking = (waiting as? ClaimsRead.Ready)?.claims?.any { it.screenPrompt == ScreenPrompt.UP } == true
    val changed by rememberUpdatedState(onChanged)
    LaunchedEffect(session, isAsking) {
        if (isAsking) lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                delay(PROMPT_POLL_MILLIS)
                val read = latest.read() as? ClaimsRead.Ready ?: continue
                val before = (waiting as? ClaimsRead.Ready)?.claims.orEmpty()
                waiting = read
                if (before.any { old -> read.claims.none { it.answerKey == old.answerKey } }) changed()
            }
        }
    }
    fun readAgain() {
        attempt++
        onChanged()
    }
    fun send(claim: WaitingClaim, call: () -> ClaimWrite<*>) {
        if (claim.id in sending) return
        sending = sending + claim.id
        outcomes = outcomes - claim.answerKey
        scope.launch {
            val outcome = outcomeOf(withContext(io) { call() })
            outcomes = if (outcome == null) outcomes - claim.answerKey else outcomes + (claim.answerKey to outcome)
            sending = sending - claim.id
            readAgain()
        }
    }
    return SeatClaimsState(
        waiting, sending, outcomes,
        confirm = { claim -> send(claim) { claims.confirm(claim.id, claim.pairingCode) } },
        reject = { claim -> send(claim) { claims.reject(claim.id) } },
        retry = { waiting = null; attempt++ },
        // With no answer the node may have made the link: what it says now is read, and nothing is said of the answer.
        makeLink = { org, seat, email -> withContext(io) { claims.makeLink(org, seat, email) }.also { if (it is ClaimWrite.NotKnown) readAgain() } },
    )
}

private fun outcomeOf(came: ClaimWrite<*>): ClaimOutcome? = when (came) {
    is ClaimWrite.Done -> ClaimOutcome.HELD.takeIf { came.value == Confirmation.HELD }
    ClaimWrite.NotKnown -> null
    else -> ClaimOutcome.FAILED
}
