package agency.android.settings.members

import agency.android.client.organization.claims.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** How the owner's answer to a waiting claim came out, where the claim is still listed: it waits for the root key's signature, or it was not sent or taken. */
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

/**
 * The claims of one admission's node. [onChanged] is told after each answer the owner sends, whatever came of it, since the org's seats and held changes may no longer be what was read.
 */
@Composable
fun rememberSeatClaims(session: Any, claims: SeatClaims, onChanged: () -> Unit, io: CoroutineContext = Dispatchers.IO): SeatClaimsState {
    var attempt by remember(session) { mutableIntStateOf(0) }
    var waiting by remember(session) { mutableStateOf<ClaimsRead?>(null) }
    var sending by remember(session) { mutableStateOf(emptySet<String>()) }
    var outcomes by remember(session) { mutableStateOf(emptyMap<String, ClaimOutcome>()) }
    val scope = rememberCoroutineScope()
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    // Read when the settings are shown and again when the app returns to them, as the people are: someone may have opened a link meanwhile.
    LaunchedEffect(session, attempt) { lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { waiting = withContext(io) { claims.waiting() } } }
    fun send(claim: WaitingClaim, call: () -> ClaimWrite<*>) {
        if (claim.id in sending) return
        sending = sending + claim.id
        outcomes = outcomes - claim.id
        scope.launch {
            val outcome = outcomeOf(withContext(io) { call() })
            outcomes = if (outcome == null) outcomes - claim.id else outcomes + (claim.id to outcome)
            sending = sending - claim.id
            attempt++
            onChanged()
        }
    }
    return SeatClaimsState(
        waiting, sending, outcomes,
        confirm = { claim -> send(claim) { claims.confirm(claim.id, claim.pairingCode) } },
        reject = { claim -> send(claim) { claims.reject(claim.id) } },
        retry = { waiting = null; attempt++ },
        makeLink = { org, seat, email -> withContext(io) { claims.makeLink(org, seat, email) } },
    )
}

private fun outcomeOf(came: ClaimWrite<*>): ClaimOutcome? = when {
    came !is ClaimWrite.Done -> ClaimOutcome.FAILED
    came.value == Confirmation.HELD -> ClaimOutcome.HELD
    else -> null
}
