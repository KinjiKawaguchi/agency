package agency.android.inbox.decision

import androidx.compose.runtime.*
import kotlinx.coroutines.*

/** UI adapter: commit optimistic state before invoking the injected submission callback. */
class DecisionSession internal constructor(initial: DecisionFlow, private val jobs: CoroutineScope,
    private val submit: suspend (DecisionAttempt) -> Boolean, private val preference: (Boolean) -> Unit) {
    var state by mutableStateOf(initial)
        private set

    fun change(next: DecisionFlow) {
        if (next.scope != state.scope || next.session != state.session) return
        val changed = state.confirmBefore != next.confirmBefore
        state = next
        if (changed) preference(next.confirmBefore)
    }

    fun apply(step: DecisionStep) {
        if (step.state.scope != state.scope || step.state.session != state.session) return
        change(step.state)
        step.attempt?.let { attempt -> jobs.launch {
            val success = try { submit(attempt) } catch (cancelled: CancellationException) { throw cancelled }
                catch (_: Exception) { false }
            change(state.complete(attempt, success))
        } }
    }
}

/** Remember only for this node/account session. The host persists the preference and any signed envelopes. */
@Composable
fun rememberDecisionSession(scope: DecisionScope, initialConfirmBefore: Boolean = true,
    onConfirmationChange: (Boolean) -> Unit, onSubmit: suspend (DecisionAttempt) -> Boolean): DecisionSession {
    val latestSubmit by rememberUpdatedState(onSubmit)
    val latestPreference by rememberUpdatedState(onConfirmationChange)
    val parent = rememberCoroutineScope()
    val jobs = remember(scope) { CoroutineScope(parent.coroutineContext + SupervisorJob(parent.coroutineContext[Job])) }
    DisposableEffect(jobs) { onDispose { jobs.cancel() } }
    return remember(scope) { DecisionSession(DecisionFlow(scope, confirmBefore = initialConfirmBefore), jobs,
        { latestSubmit(it) }, { latestPreference(it) }) }
}
