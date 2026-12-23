package agency.android.client.organization.plugins

import agency.android.client.inbox.explanation.Part
import agency.android.client.node.Failure

/** The owner's plugin panels of one unit, read only from the admitted home node. `lang` is `ja` or `en`: a built-in plugin words its parts for it. */
fun interface UnitPlugins { fun read(org: String, unit: String, lang: String): PluginsRead }
sealed interface PluginsRead {
    data class Ready(val answer: UnitPanels) : PluginsRead
    data object Denied : PluginsRead
    data class Failed(val reason: Failure) : PluginsRead
}
data class UnitPanels(val org: String, val unit: String, val panels: List<PluginPanel>)

/**
 * A plugin's panel on a unit: attached to it (`unit` is that unit) or to a unit above it. A state this client does not know is [PanelState.UNREADABLE]. `held` is what the
 * attachment holds, only on the unit's own panel and only when the node gave all of it: a panel without it can be neither set nor saved over.
 */
data class PluginPanel(val plugin: String, val label: String, val reads: String, val unit: String, val everySeconds: Long, val state: PanelState,
    val parts: List<Part>, val rules: List<PanelRule>, val held: HeldAttachment? = null)
/**
 * A rule a panel keeps. `measure` and `limit` are the node's decimal text (the limit in force, a default of the plugin's included: it is not what the owner set), never a number; `beyond` is
 * the first names that break a broken rule and how many do; `kind` says whether the limit is a maximum or a minimum. A rule whose figures do not parse makes its panel one that cannot be read.
 */
data class PanelRule(val rule: String, val label: String, val state: RuleState, val unit: RuleUnit = RuleUnit.RATIO, val measure: String? = null, val limit: String? = null,
    val beyond: Beyond? = null, val kind: RuleKind = RuleKind.AT_MOST)
/** A rule holds when its measure is at most its limit, or at least. A kind this client does not know is [OTHER]: its limit has no direction to name. */
enum class RuleKind { AT_MOST, AT_LEAST, OTHER }
/** A unit this client does not know is [OTHER]: its figure is drawn as it came, and its limit is not one to type. */
enum class RuleUnit { COUNT, PERCENT, SECONDS, RATIO, OTHER }
data class Beyond(val count: Long, val items: List<String>)
enum class PanelState { WAITING, OK, STALE, UNREADABLE }
enum class RuleState { KEPT, BROKEN, OFF, UNKNOWN }
