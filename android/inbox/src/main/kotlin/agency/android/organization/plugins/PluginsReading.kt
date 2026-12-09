package agency.android.organization.plugins

import agency.android.client.node.*
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.*

internal typealias PluginsReading = Reading<PluginsRead, Nothing>

/**
 * A unit's plugin panels are read when the 状態 tab is shown and every 30 seconds while it is, never in the background. A refusal ends the reads for this session, and so does a
 * sign-in that ended, also when the page shows again after the background. An answer that cannot be refreshed is replaced by the failure, not kept behind it.
 */
@Composable
internal fun rememberPluginsReading(source: UnitPlugins?, org: String, unit: String, lang: String, selected: Boolean,
    reads: kotlin.coroutines.CoroutineContext = Dispatchers.IO, attempt: Int = 0): PluginsReading {
    var reading by remember(source, org, unit, lang) { mutableStateOf<PluginsReading>(if (source == null) Reading.Complete(PluginsRead.Denied) else Reading.Loading) }
    var isEnded by remember(source, org, unit, lang) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, unit, lang, selected, attempt, lifecycle) {
        if (source == null || !selected) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (isActive && !isEnded && (reading as? Reading.Complete)?.value != PluginsRead.Denied) {
                val result = withContext(reads) {
                    try { source.read(org, unit, lang) } catch (failure: NodeFailure) { PluginsRead.Failed(failure.reason) }
                }
                reading = Reading.Complete(result)
                if (result == PluginsRead.Failed(Failure.NOT_ADMITTED)) isEnded = true
                else delay(30_000)
            }
        }
    }
    return reading
}

/** The rules of the unit's panels when they have been read, and none while they are asked, for a viewer who has none or when the read failed (the 状態 tab says that it cannot be read). */
internal fun rulesOfReading(reading: PluginsReading?, unit: String): List<RuleToKeep> =
    ((reading as? Reading.Complete)?.value as? PluginsRead.Ready)?.answer?.panels?.let { rulesToKeep(it, unit) }.orEmpty()
