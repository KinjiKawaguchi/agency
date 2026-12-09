package agency.android.client.organization.plugins

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/**
 * A plugin of the node's list (`GET /api/plugins`), as far as what reads it needs: its words made printable, whether it is on, where it is attached (at most
 * 100 places), whether every setting it takes has a default (so that it can be attached with none typed), and the keys it uses by name and whether each is set.
 * [keys] is `null` when the node could not tell (the member is absent), which never means that the plugin has none; an empty list means it has none. No value of a key is read.
 */
data class PluginEntry(
    val id: String, val label: String, val reads: String, val isOn: Boolean, val attachedTo: List<UnitRef>, val hasDefaults: Boolean, val keys: List<PluginKey>? = null,
)

/** A key a plugin uses: its name (made printable) and whether it is set. */
data class PluginKey(val name: String, val isSet: Boolean)

/** The plugins the node lists, each once and at most 200; an entry that cannot be read refuses the whole answer, never leaves that plugin out. */
internal fun readPluginEntries(body: String): List<PluginEntry> {
    val raw = decode<JsonObject>(body)
    val entries = raw.list("plugins").map { readPluginEntry(it.obj()) }
    requireNode(entries.size <= 200 && entries.map { it.id }.distinct().size == entries.size)
    return entries
}

/** One entry as a node answers a switch with it: the same checks as an entry of the list. */
internal fun readOnePluginEntry(body: String): PluginEntry = readPluginEntry(decode<JsonObject>(body))

private fun readPluginEntry(raw: JsonObject): PluginEntry {
    val attached = raw.list("attachedTo").map { UnitRef(it.obj().id("org"), it.obj().id("unit")) }
    requireNode(attached.size <= 100)
    val isOn = (raw["isOn"] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val settings = raw.list("settings").map { it.obj() }
    return PluginEntry(raw.text("id"), raw.label("label"), raw.label("reads"), isOn, attached, settings.all { "default" in it }, raw.keys())
}

/** The keys of an entry: absent is not known, an empty list is none, and `null`, a list that is not one, a name that is not text or a flag that is not a boolean refuse the answer. */
private fun JsonObject.keys(): List<PluginKey>? {
    val raw = this["keys"] ?: return null
    val list = raw as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(list.size <= 20)
    return list.map { key ->
        val one = key.obj()
        val isSet = (one["isSet"] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
        PluginKey(one.label("name"), isSet)
    }
}

/** An org's or a unit's id as the node writes it, the form of a path part: it is drawn in place of a name, so it is not a text someone wrote. */
private fun JsonObject.id(key: String): String = text(key).also { requireNode(it.matches(Regex("[a-z0-9][a-z0-9-]{0,39}"))) }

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
