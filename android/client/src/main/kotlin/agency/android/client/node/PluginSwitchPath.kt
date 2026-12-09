package agency.android.client.node

private val PLUGIN_SWITCH_PATH = Regex("/api/plugins/[a-z0-9][a-z0-9-]{0,39}/(on|off)")

/** The one path a plugin is turned on or off on, built from an id that is checked as a path part. */
internal fun pluginSwitchPath(plugin: String, on: Boolean): String = "/api/plugins/${pathId(plugin)}/${if (on) "on" else "off"}"

/** Whether `path` is exactly that form: a query, an extra segment, an escape, a dot segment or another verb make it another path. A switch is sent for no other. */
internal fun isPluginSwitchPath(path: String): Boolean = PLUGIN_SWITCH_PATH.matches(path)
