package agency.android.app.settings.plugins

import agency.android.app.admission.PluginsHomeNode
import agency.android.app.desk.HostState
import agency.android.client.organization.Organizations
import agency.android.client.organization.plugins.PluginListRead
import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.plugins.PluginsPane
import agency.android.settings.plugins.PluginsState
import agency.android.settings.plugins.pluginsOnCount
import agency.android.settings.plugins.rememberPlugins
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier

/** The plugins the admitted node can run and the switch of each: none for a guest, and for a node that cannot say them. */
@Composable
internal fun hostPlugins(state: HostState): PluginsState? = state.plugins?.let { host -> key(host) { rememberPlugins(host::plugins, host::switchPlugin) } }

/** The orgs' loader for the unit names of the pane: the one the owner's reads of the orgs use, and none where there is no such read. */
internal fun unitLoader(state: HostState): () -> Organizations? = { state.organizations?.organizations() }

/**
 * The row of the plugins the node can run, the owner's alone: it is left out for a node that has none to give (no route, or a viewer who is not the owner) and until the list is known, and kept
 * when a read failed, so that the owner does not lose it in an outage. Its value is how many are on, from a whole list only: a bar while the list is read or read again (after a switch that may have
 * taken effect), and 「読み込めません」 when it could not be.
 */
internal fun pluginsSettingsRow(plugins: PluginsState?, load: () -> Organizations?, words: SettingsWords): SettingsRow? {
    val reading = plugins?.reading ?: return null
    val title = words.text("rows.plugins")
    val about = words.text("about.plugins")
    return when (reading) {
        Reading.Loading -> SettingsRow("plugins", title, about, Reading.Loading) {}
        is Reading.Complete -> when (val list = reading.value) {
            PluginListRead.Denied -> null
            is PluginListRead.Ready -> SettingsRow("plugins", title, about, Reading.Complete(words.text("values.pluginsOn", "count" to pluginsOnCount(list.plugins)))) {
                PluginsPane(list.plugins, plugins.pending, plugins.failed, plugins.switch, load, words, Modifier.weight(1f))
            }
        }
        is Reading.Partial, is Reading.Unreadable -> SettingsRow("plugins", title, about, Reading.Unreadable(emptyList())) { SettingsReadFailed(words, plugins.retry) }
    }
}
