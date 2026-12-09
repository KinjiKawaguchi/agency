package agency.android.client.organization.plugins

import agency.android.client.node.Failure

/** What the node says of the plugins it can run (`GET /api/plugins`, the owner's alone): the list, or that it has none to give (a node without the route, 404). */
sealed interface PluginListRead {
    data class Ready(val plugins: List<PluginEntry>) : PluginListRead
    data object Denied : PluginListRead
}

/** The owner's turning a plugin on or off, written to the admitted home node only. */
interface PluginSwitches {
    fun switch(plugin: String, on: Boolean): PluginSwitch
}

/**
 * What a switch came to. [Done] is a 200 whose answer is the plugin as it is now, for the plugin asked and in the state asked; [Refused] is the node's answer of a refusal (its status and its
 * reason, made printable); [Failed] is a switch that did not take: nothing was sent, or the node did not take it because the sign-in ended; [NotKnown] is a switch whose answer did not come,
 * or came as one that says neither (a failure after it may have gone out, a 5xx, an answer that is not the plugin asked): it may have taken effect, and the list is to be read again.
 */
sealed interface PluginSwitch {
    data class Done(val plugin: PluginEntry) : PluginSwitch
    data class Refused(val status: Int, val reason: String) : PluginSwitch
    data class Failed(val reason: Failure) : PluginSwitch
    data object NotKnown : PluginSwitch
}
