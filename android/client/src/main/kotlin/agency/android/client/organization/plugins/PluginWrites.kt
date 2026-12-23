package agency.android.client.organization.plugins

import agency.android.client.node.Failure
import kotlinx.serialization.json.JsonObject

/** The owner's attach and detach of a plugin on a unit, written to the admitted home node only. */
interface UnitPluginWrites {
    /** Whether the node lists `ruleActions`: only then does it take `notify` and `request` for what a broken rule does. */
    val offersRuleActions: Boolean get() = false
    fun attach(org: String, unit: String, plugin: String, input: AttachInput): PluginWrite
    fun detach(org: String, unit: String, plugin: String): PluginWrite
}

data class PluginLimit(val rule: String, val limit: String)

/**
 * What a PUT sends. A PUT attaches again, so a member left out goes back to its default: `{}` is for a plugin that is not attached yet, and a save sends every member the unit's own
 * panel gave (`HeldAttachment`) with the two the owner changed.
 */
data class AttachInput(val everySeconds: Long? = null, val onBroken: List<String>? = null, val limits: List<PluginLimit>? = null, val settings: JsonObject? = null)

/** What an attachment holds, as the unit's own panel gave it back: all of it, so that a save drops nothing. */
data class HeldAttachment(val everySeconds: Long, val onBroken: List<String>, val limits: List<PluginLimit>, val settings: JsonObject)

/** The attachment as the node answers a PUT. */
data class Attached(val plugin: String, val everySeconds: Long)

/**
 * What a write came to. [Done] is a 204 for a detach and a 200 whose answer is the attachment asked for; [Refused] is the node's answer of a refusal (its status and its reason, made
 * printable); [Failed] is a write that did not take: nothing was sent, or the node did not take it; [NotKnown] is a write whose answer did not come, or came as one that says neither:
 * it may have taken effect.
 */
sealed interface PluginWrite {
    data class Done(val attached: Attached?) : PluginWrite
    data class Refused(val status: Int, val reason: String) : PluginWrite
    data class Failed(val reason: Failure) : PluginWrite
    data object NotKnown : PluginWrite
}
