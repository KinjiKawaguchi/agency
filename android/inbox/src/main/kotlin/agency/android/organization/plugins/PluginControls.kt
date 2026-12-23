package agency.android.organization.plugins

import agency.android.client.organization.UnitPageReads
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What the owner has to change a unit's plugins: the writer and what the page has read of the panels and of the node's plugins. */
internal class PluginControls(val actions: PluginActions, val specs: List<PluginSpec>, val panels: List<PluginPanel>)

/** One write at a time: a second press while one is under way does nothing. When one ends, whatever it came to, the page reads the panels again (`onEnded`). */
internal class PluginActions(private val writer: PluginWriter, private val scope: CoroutineScope, private val reads: CoroutineContext, private val onEnded: () -> Unit) {
    var outcome by mutableStateOf<PluginOutcome?>(null)
        private set
    var isWorking by mutableStateOf(false)
        private set

    val offersRuleActions: Boolean get() = writer.offersRuleActions

    fun run(write: (PluginWriter) -> PluginOutcome) {
        if (isWorking) return
        isWorking = true
        outcome = null
        scope.launch {
            val result = withContext(reads) { write(writer) }
            outcome = result.takeUnless { it == PluginOutcome.Busy }
            isWorking = false
            onEnded()
        }
    }

    fun clear() { if (!isWorking) outcome = null }
}

/** The controls of the unit's plugins, or none where the viewer has no panels or no way to write them (not the owner, or a node without plugins). */
@Composable
internal fun rememberPluginControls(page: UnitPageReads, org: String, unit: String, lang: String, panels: PluginsReading, specs: SpecsReading,
    reads: CoroutineContext, onEnded: () -> Unit): PluginControls? {
    val scope = rememberCoroutineScope()
    val plugins = page.plugins
    val specsSource = page.pluginSpecs
    val writes = page.pluginWrites
    val shown = ((panels as? Reading.Complete)?.value as? PluginsRead.Ready)?.answer?.panels
    val listed = ((specs as? Reading.Complete)?.value as? SpecsRead.Ready)?.plugins
    val ended by rememberUpdatedState(onEnded)
    val actions = remember(plugins, specsSource, writes, org, unit, lang) {
        if (plugins == null || specsSource == null || writes == null) null
        else PluginActions(PluginWriter(org, unit, lang, plugins, specsSource, writes), scope, reads) { ended() }
    }
    return if (actions == null || shown == null || listed == null) null else PluginControls(actions, listed, shown)
}
