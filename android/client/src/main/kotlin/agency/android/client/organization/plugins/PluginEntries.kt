package agency.android.client.organization.plugins

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/**
 * A plugin of the node's list (`GET /api/plugins`), as far as what reads it needs: its words made printable, whether it is on, where it is attached (at most
 * 100 places), and whether every setting it takes has a default (so that it can be attached with none typed).
 */
internal data class PluginEntry(val id: String, val label: String, val reads: String, val isOn: Boolean, val attachedTo: List<UnitRef>, val hasDefaults: Boolean)

/** The plugins the node lists, each once and at most 200; an entry that cannot be read refuses the whole answer, never leaves that plugin out. */
internal fun readPluginEntries(body: String): List<PluginEntry> {
    val raw = decode<JsonObject>(body)
    val entries = raw.list("plugins").map { readPluginEntry(it.obj()) }
    requireNode(entries.size <= 200 && entries.map { it.id }.distinct().size == entries.size)
    return entries
}

private fun readPluginEntry(raw: JsonObject): PluginEntry {
    val attached = raw.list("attachedTo").map { UnitRef(it.obj().text("org"), it.obj().text("unit")) }
    requireNode(attached.size <= 100)
    val isOn = (raw["isOn"] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val settings = raw.list("settings").map { it.obj() }
    return PluginEntry(raw.text("id"), raw.label("label"), raw.label("reads"), isOn, attached, settings.all { "default" in it })
}

private fun JsonElement.obj() = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.list(key: String) = this[key] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.text(key: String): String {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(raw.isString && raw.content.isNotEmpty())
    return raw.content
}
private fun JsonObject.label(key: String): String {
    val raw = text(key)
    requireNode(raw.codePointCount(0, raw.length) <= 200)
    return shownLabel(raw)
}
