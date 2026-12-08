package agency.android.client.organization.plugins

import agency.android.client.inbox.Me
import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/**
 * Attaches and detaches a plugin for the owner. A guest and an org of no account are refused before the network; the three ids are path parts and the one path is
 * `isPluginWritePath`'s; the write token is read first (nothing is sent if that fails) and is asked again once for the node's refusal of a stale one, and for no other 403.
 * A write whose answer did not come is [PluginWrite.NotKnown], never a failure and never done.
 */
internal class PluginWriteClient(viewer: Me, private val channel: WriteChannel) : UnitPluginWrites {
    private val allowed = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()

    override fun attach(org: String, unit: String, plugin: String, input: AttachInput): PluginWrite = try {
        val body = encode(input)
        send(HttpMethod.PUT, org, unit, plugin, body) { response ->
            val attached = readAttachment(response.body, org, unit, plugin)
            if (input.everySeconds != null && attached.everySeconds != input.everySeconds) PluginWrite.NotKnown else PluginWrite.Done(attached)
        }
    } catch (failure: NodeFailure) { PluginWrite.Failed(failure.reason) }

    override fun detach(org: String, unit: String, plugin: String): PluginWrite = try {
        send(HttpMethod.DELETE, org, unit, plugin, null) { response -> if (response.status == 204) PluginWrite.Done(null) else PluginWrite.NotKnown }
    } catch (failure: NodeFailure) { PluginWrite.Failed(failure.reason) }

    private fun send(method: HttpMethod, org: String, unit: String, plugin: String, body: String?, done: (NodeResponse) -> PluginWrite): PluginWrite {
        val path = pluginWritePath(org, unit, plugin)
        if (!allowed || org !in orgs) return PluginWrite.Refused(403, "")
        val first = sent(method, path, body)
        val response = if (isStaleToken(first)) sent(method, path, body) else first
        return when (response.status) {
            in 300..399, 401 -> PluginWrite.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> try { done(response) } catch (_: NodeFailure) { PluginWrite.NotKnown }
            429 -> PluginWrite.Refused(429, "")
            in 400..499 -> PluginWrite.Refused(response.status, reasonOf(response.body))
            else -> PluginWrite.NotKnown
        }
    }

    /** One attempt: the token, then the write. A failure before the write is a failure; the write's own, once it may have gone out, is not known. */
    private fun sent(method: HttpMethod, path: String, body: String?): NodeResponse {
        val session = channel.session()
        if (session.status in 300..399 || session.status == 401) throw NodeFailure(Failure.NOT_ADMITTED)
        requireNode(session.status in 200..299, Failure.REJECTED)
        val token = (decode<JsonObject>(session.body)["writeToken"] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: throw NodeFailure(Failure.INVALID_RESPONSE)
        requireNode(token.isNotEmpty() && token.length <= 4096 && token.all { it in '!'..'~' })
        return try { channel.send(method, path, token, body) }
        catch (failure: NodeFailure) {
            if (failure.reason == Failure.INVALID_INPUT || failure.reason == Failure.REJECTED) throw failure
            NodeResponse(0, "")
        }
    }

    private fun isStaleToken(response: NodeResponse): Boolean = response.status == 403 && reasonOf(response.body) == STALE_TOKEN

    private fun reasonOf(body: String): String = try {
        val text = ((decode<JsonObject>(body)["error"] as? JsonPrimitive)?.takeIf { it.isString }?.content).orEmpty()
        shownLabel(text).let { if (it.codePointCount(0, it.length) <= MAX_REASON) it else it.substring(0, it.offsetByCodePoints(0, MAX_REASON - 1)).trimEnd() + "…" }
    } catch (_: NodeFailure) { "" }

    private companion object {
        const val STALE_TOKEN = "missing or wrong write token"
        const val MAX_REASON = 200
    }
}

/** The body of a PUT: only the members given, bounded, and the words of the three lists checked. */
internal fun encode(input: AttachInput): String {
    input.everySeconds?.let { requireNode(it in 300..86_400, Failure.INVALID_INPUT) }
    input.onBroken?.let { words -> requireNode(words.size <= 3 && words.all { it.matches(Regex("[a-z]{1,20}")) }, Failure.INVALID_INPUT) }
    input.limits?.let { limits -> requireNode(limits.size <= 100 && limits.all { it.rule.isNotEmpty() && it.limit.isNotEmpty() && it.rule.length <= 200 && it.limit.length <= 200 }, Failure.INVALID_INPUT) }
    val body = buildJsonObject {
        input.settings?.let { put("settings", it) }
        input.limits?.let { limits -> put("limits", JsonArray(limits.map { buildJsonObject { put("rule", it.rule); put("limit", it.limit) } })) }
        input.onBroken?.let { words -> put("onBroken", JsonArray(words.map(::JsonPrimitive))) }
        input.everySeconds?.let { put("everySeconds", it) }
    }.toString()
    requireNode(body.length <= 4096, Failure.INVALID_INPUT)
    return body
}

/** The attachment a PUT answers: for the org, unit and plugin asked, and an interval that is a whole number of seconds. */
internal fun readAttachment(body: String, org: String, unit: String, plugin: String): Attached {
    val raw = decode<JsonObject>(body)
    fun text(key: String) = (raw[key] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(text("org") == org && text("unit") == unit && text("plugin") == plugin)
    val every = (raw["everySeconds"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    return Attached(plugin, every)
}
