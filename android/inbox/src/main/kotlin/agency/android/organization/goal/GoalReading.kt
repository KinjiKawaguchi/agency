package agency.android.organization.goal

import agency.android.client.node.*
import agency.android.client.organization.outcomes.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.*

/** Only a visible tab reads numbers. A refusal ends this source's session, and hidden reads cannot publish. */
@Composable
internal fun rememberGoalNumbers(source: OutcomeReads?, org: String, selected: Boolean): GoalNumbers {
    var value by remember(source, org) { mutableStateOf<GoalNumbers>(if (source == null)
        GoalNumbers.Answer(OutcomesRead.Denied) else GoalNumbers.Loading) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, selected, lifecycle) {
        if (source == null || !selected) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (value == GoalNumbers.Answer(OutcomesRead.Denied)) return@repeatOnLifecycle
            while (isActive) {
                val read = withContext(Dispatchers.IO) {
                    try { source.read(org) } catch (failure: NodeFailure) { OutcomesRead.Failed(failure.reason) }
                }
                value = GoalNumbers.Answer(read)
                if (read == OutcomesRead.Denied || read == OutcomesRead.Failed(Failure.NOT_ADMITTED)) break
                delay(60_000)
            }
        }
    }
    return value
}
