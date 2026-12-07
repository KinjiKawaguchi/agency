package agency.android.organization.tasks

import agency.android.client.node.*
import agency.android.client.organization.tasks.*
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.*

/** One access read belongs to the page; only the visible tab refreshes it. Refusals end this session's loop. */
@Composable
internal fun rememberTasksReading(source: UnitTasks?, org: String, selected: Boolean, attempt: Int,
    reads: kotlin.coroutines.CoroutineContext = Dispatchers.IO): TasksReading {
    var reading by remember(source, org) { mutableStateOf<TasksReading>(if (source == null)
        Reading.Complete(TasksRead.Denied) else Reading.Loading) }
    val visible by rememberUpdatedState(selected)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, lifecycle, attempt) {
        if (source == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if ((reading as? Reading.Complete)?.value == TasksRead.Denied) return@repeatOnLifecycle
            var first = true
            while (isActive) {
                if (first || visible) {
                    val result = withContext(reads) {
                        try { source.read(org) } catch (failure: NodeFailure) { TasksRead.Failed(failure.reason) }
                    }
                    reading = Reading.Complete(result)
                    if (result == TasksRead.Denied || result == TasksRead.Failed(Failure.NOT_ADMITTED)) break
                }
                first = false
                delay(30_000)
            }
        }
    }
    return reading
}
