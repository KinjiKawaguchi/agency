package agency.android.settings.plugins

import agency.android.client.organization.Organizations
import agency.android.client.organization.plugins.PluginEntry
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** How many plugins are on, of a list that is known. */
fun pluginsOnCount(plugins: List<PluginEntry>): Int = plugins.count { it.isOn }

/**
 * The plugins the node can run, in the node's order: the ones that are on, then the ones that can be turned on (only when there is one), each with its name, what it reads, where it is attached
 * while it is on, the keys it uses (by name and whether each is set, never a value), and the switch at its end. A switch that is out says so and is not pressed twice; one that ended in a failure
 * says which kind, in the agreed words and never the node's own. Where a plugin is attached to units is a matter for the unit's own page: the pane only says that.
 */
@Composable
fun PluginsPane(
    plugins: List<PluginEntry>, pending: Map<String, Boolean>, failed: Map<String, SwitchFailure>, onSwitch: (String, Boolean) -> Unit,
    load: () -> Organizations?, words: SettingsWords, modifier: Modifier = Modifier,
) {
    val on = plugins.filter { it.isOn }
    val off = plugins.filterNot { it.isOn }
    val attachedOrgs = on.flatMap { plugin -> plugin.attachedTo.map { it.org } }.toSet()
    val names = rememberUnitNames(attachedOrgs, load)
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(words.text("plugins.on"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
        if (on.isEmpty()) Text(words.text("plugins.noneOn"), Modifier.testTag("plugins-none-on"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        on.forEach { PluginLine(it, names, attachedOrgs.size > 1, pending[it.id], failed[it.id], onSwitch, words) }
        if (off.isNotEmpty()) {
            Text(words.text("plugins.available"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
            off.forEach { PluginLine(it, names, false, pending[it.id], failed[it.id], onSwitch, words) }
        }
        Text(words.text("plugins.attachHint"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun PluginLine(
    plugin: PluginEntry, names: UnitNames, withOrg: Boolean, pending: Boolean?, failed: SwitchFailure?, onSwitch: (String, Boolean) -> Unit, words: SettingsWords,
) {
    Column(Modifier.fillMaxWidth().testTag("plugin-${plugin.id}"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(plugin.label, style = MaterialTheme.typography.bodyLarge)
        val separator = words.text("plugins.separator")
        val attached = if (plugin.isOn) plugin.attachedTo.map { names.label(it.org, it.unit, withOrg) } else emptyList()
        Text(
            plugin.reads + (if (attached.isEmpty()) "" else " · " + words.text("plugins.attachedTo") + attached.joinToString(separator)),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Keys(plugin, words, separator)
        failed?.let {
            val key = when (it) { SwitchFailure.REFUSED -> "refused"; SwitchFailure.UNREACHABLE -> "unreachable"; SwitchFailure.COULD_NOT_ANSWER -> "couldNotAnswer" }
            Text(words.text("plugins.switchFailed.$key"), Modifier.testTag("plugin-failed-${plugin.id}").semantics { liveRegion = LiveRegionMode.Polite },
                color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        }
        val label = when {
            pending == true -> words.text("plugins.turningOn")
            pending == false -> words.text("plugins.turningOff")
            plugin.isOn -> words.text("plugins.turnOff", "name" to plugin.label)
            else -> words.text("plugins.turnOn", "name" to plugin.label)
        }
        OutlinedButton({ onSwitch(plugin.id, !plugin.isOn) }, Modifier.heightIn(min = 48.dp).testTag("plugin-switch-${plugin.id}"), enabled = pending == null) { Text(label) }
    }
}

/** The keys a plugin uses: nothing for one that uses none, and that they could not be read where the node could not tell. */
@Composable
private fun Keys(plugin: PluginEntry, words: SettingsWords, separator: String) {
    val keys = plugin.keys
    val text = when {
        keys == null -> words.text("plugins.keysUnreadable")
        keys.isEmpty() -> return
        else -> words.text("plugins.keys") + keys.joinToString(separator) { words.text(if (it.isSet) "plugins.key.set" else "plugins.key.notSet", "name" to it.name) }
    }
    Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}
