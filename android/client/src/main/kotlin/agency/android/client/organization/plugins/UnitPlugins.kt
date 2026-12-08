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
data class PanelRule(val rule: String, val label: String, val state: RuleState)
enum class PanelState { WAITING, OK, STALE, UNREADABLE }
enum class RuleState { KEPT, BROKEN, OFF, UNKNOWN }
