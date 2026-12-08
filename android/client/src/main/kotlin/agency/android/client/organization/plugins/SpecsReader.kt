package agency.android.client.organization.plugins

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/** The plugins the node lists: each once, with the words made printable, and where it is attached (at most 100 places). */
internal fun readSpecs(body: String): List<PluginSpec> {
    val raw = decode<JsonObject>(body)
    val plugins = raw.list("plugins").map { readSpec(it.obj()) }
    requireNode(plugins.size <= 200 && plugins.map { it.id }.distinct().size == plugins.size)
    return plugins
}

private fun readSpec(raw: JsonObject): PluginSpec {
    val attached = raw.list("attachedTo").map { UnitRef(it.obj().text("org"), it.obj().text("unit")) }
    requireNode(attached.size <= 100)
    val isOn = (raw["isOn"] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val settings = raw.list("settings").map { it.obj() }
    return PluginSpec(raw.text("id"), raw.label("label"), raw.label("reads"), isOn && settings.all { "default" in it }, attached)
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
