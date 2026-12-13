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
    val panels = raw.list("panels").map { readPanel(it.obj(), unit) }
    requireNode(panels.size <= 100 && panels.map { it.plugin }.distinct().size == panels.size)
    return UnitPanels(org, unit, panels)
}

private fun readPanel(raw: JsonObject, shownUnit: String): PluginPanel {
    val plugin = raw.text("plugin")
    val label = raw.label("label")
    val reads = raw.label("reads")
    val unit = raw.text("unit")
    val everySeconds = raw.count("everySeconds")
    requireNode(everySeconds >= 1)
    val declared = states[raw.text("state", nonempty = false)] ?: PanelState.UNREADABLE
    val read = raw.list("rules").map { readRule(it.obj()) }
    val rules = read.filterNotNull()
    requireNode(read.size <= 100 && rules.map { it.rule }.distinct().size == rules.size)
    // A rule whose figures do not parse makes the panel one that cannot be read: none of its rules is drawn, and nothing of it is kept but its name.
    val areRulesReadable = rules.size == read.size
    val parts = if (declared == PanelState.OK && areRulesReadable) readPluginParts(raw["parts"]) else emptyList()
    val state = if (parts == null || !areRulesReadable) PanelState.UNREADABLE else declared
    return PluginPanel(plugin, label, reads, unit, everySeconds, state, parts.orEmpty(), rules.takeIf { areRulesReadable }.orEmpty(),
        if (unit == shownUnit) readHeld(raw, everySeconds) else null)
}

/** What the unit's own attachment holds, if the node gave all three members and they are what a PUT takes back; otherwise none, and the panel is not one that can be set. */
private fun readHeld(raw: JsonObject, everySeconds: Long): HeldAttachment? {
    val onBroken = raw["onBroken"] as? JsonArray ?: return null
    val limits = raw["limits"] as? JsonArray ?: return null
    val settings = raw["settings"] as? JsonObject ?: return null
    return try {
        requireNode(onBroken.size <= 3 && limits.size <= 100 && settings.size <= 64)
        val words = onBroken.map { (it as? JsonPrimitive)?.takeIf { word -> word.isString }?.content?.also { word -> requireNode(word.matches(Regex("[a-z]{1,20}"))) } ?: throw NodeFailure(Failure.INVALID_RESPONSE) }
        val limited = limits.map { PluginLimit(it.obj().text("rule"), it.obj().text("limit")) }
        settings.forEach { (name, value) -> requireNode(name.isNotEmpty() && name.length <= 80 && isSettingValue(value)) }
        HeldAttachment(everySeconds, words, limited, settings)
    } catch (_: NodeFailure) { null }
}

/** A setting's value is a text, a whole number or lines (a list of texts). */
private fun isSettingValue(value: JsonElement): Boolean = when (value) {
    is JsonPrimitive -> if (value.isString) value.content.length <= 2000 else value.longOrNull != null
    is JsonArray -> value.size <= 100 && value.all { it is JsonPrimitive && it.isString && it.content.length <= 2000 }
    else -> false
}

private val ruleKinds = mapOf("atMost" to RuleKind.AT_MOST, "atLeast" to RuleKind.AT_LEAST)
private val ruleUnits = mapOf("count" to RuleUnit.COUNT, "percent" to RuleUnit.PERCENT, "seconds" to RuleUnit.SECONDS, "ratio" to RuleUnit.RATIO)

/** A target's value as the node writes it: an optional `-`, 1 to 15 digits with no leading zero, and an optional fraction of 1 to 6 digits that does not end in `0`. */
private val TARGET_VALUE = Regex("-?(0|[1-9][0-9]{0,14})(\\.[0-9]{0,5}[1-9])?")

/** The rule, or `null` when its figures do not parse: the other members are checked as before and fail the answer. */
private fun readRule(raw: JsonObject): PanelRule? {
    val kind = ruleKinds[raw.text("kind")] ?: RuleKind.OTHER
    val unit = ruleUnits[raw.text("unit")] ?: RuleUnit.RATIO
    val rule = raw.text("rule")
    val label = raw.label("label")
    val state = ruleStates[raw.text("state", nonempty = false)] ?: RuleState.UNKNOWN
    val measure = raw.figure("measure")
    val limit = raw.figure("limit")
    val beyond = raw.beyond()
    if (measure == null && "measure" in raw || limit == null && "limit" in raw || beyond == null && "beyond" in raw) return null
    return PanelRule(rule, label, state, unit, measure, limit, beyond, kind)
}

/** A figure that is there as a decimal text; `null` when it is left out or is not one (the caller tells the two apart). */
private fun JsonObject.figure(key: String): String? = (this[key] as? JsonPrimitive)?.takeIf { it.isString && TARGET_VALUE.matches(it.content) }?.content

/** The names that break a rule: at most 10, printable, and no more of them than how many there are in all; `null` when left out or malformed. */
private fun JsonObject.beyond(): Beyond? {
    val raw = this["beyond"] as? JsonObject ?: return null
    val count = (raw["count"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull?.takeIf { it in 0..9_007_199_254_740_991L } ?: return null
    val items = (raw["items"] as? JsonArray)?.takeIf { it.size <= 10 }?.map { item ->
        val text = (item as? JsonPrimitive)?.takeIf { it.isString && it.content.codePointCount(0, it.content.length) <= 200 }?.content ?: return null
        shownLabel(text)
    } ?: return null
    return Beyond(count, items).takeIf { count >= items.size }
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
