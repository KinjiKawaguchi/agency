package agency.android.app.admission

import agency.android.client.organization.plugins.PluginSwitch
import agency.android.client.organization.plugins.PluginListRead

/** Optional reader and switch of the plugins the home node can run, supplied by an admitted node adapter. */
internal interface PluginsHomeNode {
    /** The plugins the node can run; a failure is a [agency.android.client.node.NodeFailure]. */
    fun plugins(): PluginListRead

    /** Turns a plugin on or off: what the switch came to, never an exception for a write that may have gone out. */
    fun switchPlugin(plugin: String, on: Boolean): PluginSwitch
}
