package agency.android.client.node

private val PLUGIN_WRITE_PATH = Regex("/api/orgs/$ID_PATTERN/units/$ID_PATTERN/plugins/$ID_PATTERN")

/** The one path a plugin is attached to a unit and detached from it on, built from three ids that are checked as path parts. */
internal fun pluginWritePath(org: String, unit: String, plugin: String): String = "/api/orgs/${pathId(org)}/units/${pathId(unit)}/plugins/${pathId(plugin)}"

/** Whether `path` is exactly that form: a query, an extra segment, an escape or a dot segment make it another path. PUT and DELETE are sent for no other. */
internal fun isPluginWritePath(path: String): Boolean = PLUGIN_WRITE_PATH.matches(path)
