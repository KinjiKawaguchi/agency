package agency.android.organization.plugins

import agency.android.client.node.*
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.*

internal typealias SpecsReading = Reading<SpecsRead, Nothing>

/** The node's plugins, read as the panels are (when the tab is shown, every 30 seconds while it is, again when `attempt` changes) and under the same stops. */
@Composable
internal fun rememberSpecsReading(source: UnitPluginSpecs?, org: String, unit: String, selected: Boolean, attempt: Int,
    reads: kotlin.coroutines.CoroutineContext = Dispatchers.IO): SpecsReading {
    var reading by remember(source, org, unit) { mutableStateOf<SpecsReading>(if (source == null) Reading.Complete(SpecsRead.Denied) else Reading.Loading) }
    var isEnded by remember(source, org, unit) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, unit, selected, attempt, lifecycle) {
        if (source == null || !selected) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (isActive && !isEnded && (reading as? Reading.Complete)?.value != SpecsRead.Denied) {
                val result = withContext(reads) { try { source.read() } catch (failure: NodeFailure) { SpecsRead.Failed(failure.reason) } }
                reading = Reading.Complete(result)
                if (result == SpecsRead.Failed(Failure.NOT_ADMITTED)) isEnded = true else delay(30_000)
            }
        }
    }
    return reading
}
