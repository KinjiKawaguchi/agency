package agency.android.client.organization.plugins

import agency.android.client.inbox.Me
import agency.android.client.node.*
import kotlinx.serialization.json.*

/**
 * Turns a plugin on or off for the owner. A guest is refused before the network; the id is a path part and the one path is `isPluginSwitchPath`'s; the write token is read first (nothing is
 * sent if that fails) and is asked again once for the node's refusal of a stale one, and for no other 403 (a switch is the same when it is sent again). A switch whose answer did not come, or is
 * not the plugin asked in the state asked, is [PluginSwitch.NotKnown], never a failure and never done.
 */
internal class PluginSwitchClient(viewer: Me, private val channel: WriteChannel) : PluginSwitches {
    private val allowed = !viewer.isGuest
    private val write = AccountWrite(channel)

    override fun switch(plugin: String, on: Boolean): PluginSwitch = try {
        val path = pluginSwitchPath(plugin, on)
        requireNode(isPluginSwitchPath(path), Failure.INVALID_INPUT)
        if (!allowed) PluginSwitch.Refused(403, "") else {
            val response = write.send(HttpMethod.POST, path, "{}")
            when (response.status) {
                in 300..399, 401 -> PluginSwitch.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> try { done(response.body, plugin, on) } catch (_: NodeFailure) { PluginSwitch.NotKnown }
                429 -> PluginSwitch.Refused(429, "")
                in 400..499 -> PluginSwitch.Refused(response.status, refusalReason(response.body))
                else -> PluginSwitch.NotKnown
            }
        }
    } catch (failure: NodeFailure) { PluginSwitch.Failed(failure.reason) }

    /** The answer is the plugin asked, in the state asked: any other is not a switch that is shown as done. */
    private fun done(body: String, plugin: String, on: Boolean): PluginSwitch {
        val entry = readOnePluginEntry(body)
        return if (entry.id == plugin && entry.isOn == on) PluginSwitch.Done(entry) else PluginSwitch.NotKnown
    }
}
