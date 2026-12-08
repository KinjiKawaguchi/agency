package agency.android.client.organization.plugins

import agency.android.client.inbox.explanation.Part
import agency.android.client.inbox.explanation.readPluginParts
import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

private val states = mapOf("waiting" to PanelState.WAITING, "ok" to PanelState.OK, "stale" to PanelState.STALE, "unreadable" to PanelState.UNREADABLE)
private val ruleStates = mapOf("ok" to RuleState.KEPT, "broken" to RuleState.BROKEN, "off" to RuleState.OFF, "unknown" to RuleState.UNKNOWN)

/**
 * The answer's identity is checked before anything reaches a screen: the org and unit are the ones asked, a plugin has one panel, and the words a plugin wrote are made
 * printable. A state word this client does not know is a panel that cannot be read and a rule that is not known, never the good one. Only a current answer's parts are kept;
 * parts that do not parse make the panel one that cannot be read, not the whole answer a failure.
 */
internal fun readPlugins(body: String, org: String, unit: String): UnitPanels {
    val raw = decode<JsonObject>(body)
    requireNode(raw.text("org") == org && raw.text("unit") == unit)
    val panels = raw.list("panels").map { readPanel(it.obj()) }
    requireNode(panels.size <= 100 && panels.map { it.plugin }.distinct().size == panels.size)
    return UnitPanels(org, unit, panels)
}

private fun readPanel(raw: JsonObject): PluginPanel {
    val plugin = raw.text("plugin")
    val label = raw.label("label")
    val reads = raw.label("reads")
    val unit = raw.text("unit")
    val everySeconds = raw.count("everySeconds")
    requireNode(everySeconds >= 1)
    val declared = states[raw.text("state", nonempty = false)] ?: PanelState.UNREADABLE
    val rules = raw.list("rules").map { readRule(it.obj()) }
    requireNode(rules.size <= 100 && rules.map { it.rule }.distinct().size == rules.size)
    val parts = if (declared == PanelState.OK) readPluginParts(raw["parts"]) else emptyList()
    val state = if (parts == null) PanelState.UNREADABLE else declared
    return PluginPanel(plugin, label, reads, unit, everySeconds, state, parts.orEmpty(), rules)
}

private fun readRule(raw: JsonObject): PanelRule {
    raw.text("kind")
    raw.text("unit")
    return PanelRule(raw.text("rule"), raw.label("label"), ruleStates[raw.text("state", nonempty = false)] ?: RuleState.UNKNOWN)
}

private fun JsonElement.obj() = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.list(key: String) = this[key] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.text(key: String, nonempty: Boolean = true): String {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(raw.isString && (!nonempty || raw.content.isNotEmpty()))
    return raw.content
}
private fun JsonObject.label(key: String): String {
    val raw = text(key)
    requireNode(raw.codePointCount(0, raw.length) <= 200)
    return shownLabel(raw)
}
private fun JsonObject.count(key: String): Long {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val value = raw.longOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value in 0..9_007_199_254_740_991L)
    return value
}
