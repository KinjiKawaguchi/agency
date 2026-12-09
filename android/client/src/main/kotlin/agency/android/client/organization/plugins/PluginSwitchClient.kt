package agency.android.client.organization.plugins

import agency.android.client.inbox.Me
import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/**
 * Turns a plugin on or off for the owner. A guest is refused before the network; the id is a path part and the one path is `isPluginSwitchPath`'s; the write token is read first (nothing is
 * sent if that fails) and is asked again once for the node's refusal of a stale one, and for no other 403 (a switch is the same when it is sent again). A switch whose answer did not come, or is
 * not the plugin asked in the state asked, is [PluginSwitch.NotKnown], never a failure and never done.
 */
internal class PluginSwitchClient(viewer: Me, private val channel: WriteChannel) : PluginSwitches {
    private val allowed = !viewer.isGuest

    override fun switch(plugin: String, on: Boolean): PluginSwitch = try {
        val path = pluginSwitchPath(plugin, on)
        requireNode(isPluginSwitchPath(path), Failure.INVALID_INPUT)
        if (!allowed) PluginSwitch.Refused(403, "") else {
            val first = sent(path)
            val response = if (isStaleToken(first)) sent(path) else first
            when (response.status) {
                in 300..399, 401 -> PluginSwitch.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> try { done(response.body, plugin, on) } catch (_: NodeFailure) { PluginSwitch.NotKnown }
                429 -> PluginSwitch.Refused(429, "")
                in 400..499 -> PluginSwitch.Refused(response.status, reasonOf(response.body))
                else -> PluginSwitch.NotKnown
            }
        }
    } catch (failure: NodeFailure) { PluginSwitch.Failed(failure.reason) }

    /** The answer is the plugin asked, in the state asked: any other is not a switch that is shown as done. */
    private fun done(body: String, plugin: String, on: Boolean): PluginSwitch {
        val entry = readOnePluginEntry(body)
        return if (entry.id == plugin && entry.isOn == on) PluginSwitch.Done(entry) else PluginSwitch.NotKnown
    }

    /** One attempt: the token, then the write. A failure before the write is a failure; the write's own, once it may have gone out, is not known. */
    private fun sent(path: String): NodeResponse {
        val session = channel.session()
        if (session.status in 300..399 || session.status == 401) throw NodeFailure(Failure.NOT_ADMITTED)
        requireNode(session.status in 200..299, Failure.REJECTED)
        val token = (decode<JsonObject>(session.body)["writeToken"] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: throw NodeFailure(Failure.INVALID_RESPONSE)
        requireNode(token.isNotEmpty() && token.length <= 4096 && token.all { it in '!'..'~' })
        return try { channel.send(HttpMethod.POST, path, token, "{}") }
        catch (failure: NodeFailure) {
            if (failure.reason == Failure.INVALID_INPUT || failure.reason == Failure.REJECTED) throw failure
            NodeResponse(0, "")
        }
    }

    private fun isStaleToken(response: NodeResponse): Boolean = response.status == 403 && reasonOf(response.body) == STALE_WRITE_TOKEN

    private fun reasonOf(body: String): String = try {
        val text = ((decode<JsonObject>(body)["error"] as? JsonPrimitive)?.takeIf { it.isString }?.content).orEmpty()
        shownLabel(text).let { if (it.codePointCount(0, it.length) <= MAX_REASON) it else it.substring(0, it.offsetByCodePoints(0, MAX_REASON - 1)).trimEnd() + "…" }
    } catch (_: NodeFailure) { "" }

    private companion object {
        const val MAX_REASON = 200
    }
}
