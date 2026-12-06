package agency.android.inbox.decision

import androidx.compose.runtime.*
import kotlinx.coroutines.*
import java.time.Clock
import java.time.Duration

/** UI adapter: commit optimistic state before invoking the injected submission callback. */
class DecisionSession constructor(initial: DecisionFlow, private val jobs: CoroutineScope,
    private val submit: suspend (DecisionAttempt) -> DecisionResult, private val preference: (Boolean) -> Unit,
    internal val clock: Clock = Clock.systemUTC(), private val onSignInRequired: () -> Unit = {},
    private val onDiscard: suspend (DecisionCommand) -> Unit = {},
    private val canSendNow: (DecisionCommand) -> Boolean = { true }) {
    var state by mutableStateOf(initial)
        private set

    fun change(next: DecisionFlow) {
        if (next.scope != state.scope || next.session != state.session) return
        val changed = state.confirmBefore != next.confirmBefore
        state = next
        if (changed) preference(next.confirmBefore)
        scheduleRetries()
    }

    private var retryTimer: Job? = null

    /** Call when the host can send again (a fresh sign-in, an org paired): a decision that waits for it is tried at its time. */
    fun wake() = scheduleRetries()

    /**
     * A decision that did not reach the node is sent again by itself, at its time ([RecentDecision.nextTryAt]; at once when it has none, as one
     * kept from an earlier session), as the web and the iPhone do. The timer tries every decision due by the time it waited for, so a clock that
     * stands still cannot make it wait again for nothing.
     */
    private fun scheduleRetries() {
        retryTimer?.cancel()
        val waiting = state.recent.filter { isSentAgainByItself(it) && it.command.id !in discarding && canSendNow(it.command) }
        if (waiting.isEmpty()) return
        val now = clock.instant()
        val first = waiting.minOf { it.nextTryAt ?: now }
        retryTimer = jobs.launch {
            delay(Duration.between(now, first).toMillis().coerceAtLeast(0))
            retryTimer = null
            waiting.filter { (it.nextTryAt ?: now) <= first }.forEach { entry ->
                val current = state.recent.firstOrNull { it.command.id == entry.command.id }
                if (current != null && isSentAgainByItself(current) && current.tries == entry.tries && current.command.id !in discarding)
                    apply(state.retry(current.command.id, canSendNow(current.command), clock.instant()))
            }
        }
    }

    private fun isSentAgainByItself(entry: RecentDecision): Boolean =
        (entry.result as? DecisionResult.Retryable)?.kind == RetryKind.SEND_AGAIN

    private var discarding: Set<String> = emptySet()

    fun retry(id: String, ready: Boolean) {
        if (id !in discarding) apply(state.retry(id, ready, clock.instant()))
    }

    /** Call only after the host has verified a fresh sign-in for this node/account. */
    fun resumeAfterSignIn(scope: DecisionScope, ready: Boolean, canResume: (DecisionCommand) -> Boolean = { true }) {
        if (scope != state.scope || !ready) return
        val waiting = state.recent.filter { it.command.id !in discarding && canResume(it.command) &&
            (it.result as? DecisionResult.Retryable)?.kind == RetryKind.SIGN_IN }
        waiting.forEach { apply(state.retry(it.command.id, ready, clock.instant(), signInCompleted = true)) }
    }

    /** The host must remove retained data and cancel its retries before returning. */
    fun discard(id: String) {
        val entry = state.recent.firstOrNull { it.command.id == id && it.needsAttention } ?: return
        if (id in discarding) return
        discarding = discarding + id
        jobs.launch {
            try {
                onDiscard(entry.command)
                change(state.discard(id))
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { /* Retain the row until durable cleanup succeeds. */ }
            finally { discarding = discarding - id }
        }
    }

    fun refreshExpiry() = change(state.expire(clock.instant()))

    fun apply(step: DecisionStep) {
        if (step.state.scope != state.scope || step.state.session != state.session) return
        change(step.state)
        step.attempt?.let { attempt -> jobs.launch {
            val result = try { submit(attempt) } catch (cancelled: CancellationException) { throw cancelled }
                catch (_: DecisionNotSent) { change(state.notSent(attempt)); return@launch }
                catch (_: Exception) { DecisionResult.Unexpected() }
            change(state.complete(attempt, result, clock.instant()))
            if (state.recent.any { it.attempt == attempt &&
                    (it.result as? DecisionResult.Retryable)?.kind == RetryKind.SIGN_IN }) onSignInRequired()
        } }
    }
}

/** Remember only for this node/account session. The host persists the preference and any signed envelopes. */
@Composable
fun rememberDecisionSession(scope: DecisionScope, initialConfirmBefore: Boolean = true,
    onConfirmationChange: (Boolean) -> Unit, onSubmit: suspend (DecisionAttempt) -> DecisionResult,
    clock: Clock = Clock.systemUTC(), onSignInRequired: () -> Unit = {},
    onDiscard: suspend (DecisionCommand) -> Unit = {}): DecisionSession {
    val latestDiscard by rememberUpdatedState(onDiscard)
    val latestSignIn by rememberUpdatedState(onSignInRequired)
    val latestSubmit by rememberUpdatedState(onSubmit)
    val latestPreference by rememberUpdatedState(onConfirmationChange)
    val parent = rememberCoroutineScope()
    val jobs = remember(scope) { CoroutineScope(parent.coroutineContext + SupervisorJob(parent.coroutineContext[Job])) }
    DisposableEffect(jobs) { onDispose { jobs.cancel() } }
    val session = remember(scope, clock) { DecisionSession(DecisionFlow(scope, confirmBefore = initialConfirmBefore), jobs,
        { latestSubmit(it) }, { latestPreference(it) }, clock, { latestSignIn() }, { latestDiscard(it) }) }
    return session
}

/** Applies equally to remembered sessions and sessions retained by an application host. */
@Composable
internal fun ObserveDecisionExpiry(session: DecisionSession) {
    LaunchedEffect(session, session.state.recent) {
        session.refreshExpiry()
        session.state.recent.mapNotNull { it.retryExpiresAt }.minOrNull()?.let { expires ->
            delay(Duration.between(session.clock.instant(), expires).toMillis().coerceAtLeast(1))
            session.refreshExpiry()
        }
    }
}


/** The host may throw this only before any signed decision was retained or submitted. */
class DecisionNotSent : Exception("Nothing was sent.")
