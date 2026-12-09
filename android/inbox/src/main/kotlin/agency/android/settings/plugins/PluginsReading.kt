package agency.android.settings.plugins

import agency.android.client.node.Failure
import agency.android.client.organization.plugins.PluginEntry
import agency.android.client.organization.plugins.PluginListRead
import agency.android.client.organization.plugins.PluginSwitch
import agency.android.client.reading.Reading
import agency.android.settings.readHome
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Which of the agreed sentences a switch that did not come to its end says; never the node's own words. */
enum class SwitchFailure { REFUSED, UNREACHABLE, COULD_NOT_ANSWER }

/**
 * What the settings hold of the plugins: the list as the node last answered it (a bar while it is not known), the switches that are out (the state each was asked for), the failure each last
 * switch ended in, and the ways to read again and to switch. The list changes only from the node's answers, never ahead of one.
 */
class PluginsState(
    val reading: Reading<PluginListRead, Nothing>, val pending: Map<String, Boolean>, val failed: Map<String, SwitchFailure>,
    val retry: () -> Unit, val switch: (String, Boolean) -> Unit,
)

/** What is held, with the rules that change it kept apart from the screen: each is a pure step. */
internal data class PluginsHeld(
    val reading: Reading<PluginListRead, Nothing> = Reading.Loading,
    val pending: Map<String, Boolean> = emptyMap(),
    val failed: Map<String, SwitchFailure> = emptyMap(),
    /** How many answers of the list there have been, and asks for it again: a switch is answered for the list it was asked of, and not for a newer one. */
    val answers: Int = 0,
    /** How many times the list was asked for again after a switch that may have taken effect. */
    val rereads: Int = 0,
    val isEnded: Boolean = false,
)

/** The list answered (or could not): it is what the node says now, and a sign-in end stops the reads for good. */
internal fun PluginsHeld.afterRead(read: Reading<PluginListRead, Nothing>, isEnded: Boolean): PluginsHeld =
    copy(reading = read, answers = answers + 1, isEnded = this.isEnded || isEnded)

/** The plugins as the list holds them, when it is known. */
internal fun PluginsHeld.known(): List<PluginEntry>? = ((reading as? Reading.Complete)?.value as? PluginListRead.Ready)?.plugins

/** A switch is asked only of a plugin the known list has, not while one is out for it, and not once the sign-in ended. */
internal fun PluginsHeld.mayAsk(plugin: String): Boolean = !isEnded && plugin !in pending && known()?.any { it.id == plugin } == true

internal fun PluginsHeld.asked(plugin: String, on: Boolean): PluginsHeld = copy(pending = pending + (plugin to on), failed = failed - plugin)

/**
 * What the held state becomes when a switch asked of the list at [startedAt] came to [result]. An answer for a list that has been answered since is dropped: the newer answer is what the
 * node said, unless the switch may have taken effect: the list that came in between may have been answered before it did, so it is read again. A switch that may have taken effect is not the
 * old state: the list is not known until it is read again. Only a refusal keeps the line as it was.
 */
internal fun PluginsHeld.afterSwitch(plugin: String, result: PluginSwitch, startedAt: Int): PluginsHeld {
    val settled = copy(pending = pending - plugin)
    if (startedAt != answers) return if (result.mayHaveTakenEffect()) settled.reread(plugin, null) else settled
    return when (result) {
        is PluginSwitch.Done -> settled.copy(
            reading = Reading.Complete(PluginListRead.Ready(known().orEmpty().map { if (it.id == result.plugin.id) result.plugin else it })),
            failed = failed - plugin,
        )
        is PluginSwitch.Refused -> if (result.status == 404) settled.reread(plugin, null) else settled.copy(failed = failed + (plugin to SwitchFailure.REFUSED))
        is PluginSwitch.Failed -> when (result.reason) {
            Failure.NOT_ADMITTED -> settled.copy(failed = failed + (plugin to SwitchFailure.REFUSED), isEnded = true)
            Failure.TRANSPORT -> settled.copy(failed = failed + (plugin to SwitchFailure.UNREACHABLE))
            else -> settled.copy(failed = failed + (plugin to SwitchFailure.COULD_NOT_ANSWER))
        }
        PluginSwitch.NotKnown -> settled.reread(plugin, SwitchFailure.COULD_NOT_ANSWER)
    }
}

private fun PluginSwitch.mayHaveTakenEffect(): Boolean = this is PluginSwitch.Done || this == PluginSwitch.NotKnown || (this is PluginSwitch.Refused && status == 404)

private fun PluginsHeld.reread(plugin: String, failure: SwitchFailure?): PluginsHeld =
    copy(reading = Reading.Loading, answers = answers + 1, rereads = rereads + 1, failed = if (failure == null) failed - plugin else failed + (plugin to failure))

/**
 * The plugins the node can run, read when the settings are shown and again when the app returns to them, never in the background and never polled, and the switch of each. A sign-in end
 * stops the reads for good. The state belongs to `source`: another one starts afresh, and the answer of the old one is not shown while the new one is read, nor is a switch's answer that comes
 * back after it.
 */
@Composable
fun rememberPlugins(source: () -> PluginListRead, switcher: (String, Boolean) -> PluginSwitch, reads: CoroutineContext = Dispatchers.IO): PluginsState {
    var held by remember(source) { mutableStateOf(PluginsHeld()) }
    val scope = rememberCoroutineScope()
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, held.rereads) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (!held.isEnded) {
                val answer = withContext(reads) { readHome(source) }
                held = held.afterRead(answer.first, answer.second)
            }
        }
    }
    return PluginsState(held.reading, held.pending, held.failed, { if (!held.isEnded) held = held.copy(reading = Reading.Loading, answers = held.answers + 1, rereads = held.rereads + 1) }) { plugin, on ->
        if (held.mayAsk(plugin)) {
            val startedAt = held.answers
            held = held.asked(plugin, on)
            scope.launch {
                val result = withContext(reads) { switcher(plugin, on) }
                held = held.afterSwitch(plugin, result, startedAt)
            }
        }
    }
}
