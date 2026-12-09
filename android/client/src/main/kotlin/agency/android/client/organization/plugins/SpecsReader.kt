package agency.android.client.organization.plugins

/** The plugins the node lists for the add sheet: each once, with the words made printable, and where it is attached; one can be attached when it is on and takes no setting without a default. */
internal fun readSpecs(body: String): List<PluginSpec> =
    readPluginEntries(body).map { PluginSpec(it.id, it.label, it.reads, it.isOn && it.hasDefaults, it.attachedTo) }
