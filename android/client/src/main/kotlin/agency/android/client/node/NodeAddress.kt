package agency.android.client.node

import java.net.URI
import java.util.Locale

/** One origin only. Plain HTTP is limited to literal loopback addresses for test nodes. */
class NodeAddress private constructor(val origin: String) {
    companion object {
        fun parse(input: String): NodeAddress {
            val uri = try { URI(input.trim()) } catch (_: Exception) {
                throw NodeFailure(Failure.INVALID_ADDRESS)
            }
            val scheme = uri.scheme?.lowercase(Locale.ROOT)
            val host = uri.host?.lowercase(Locale.ROOT)
            requireNode(scheme in setOf("https", "http") && !host.isNullOrEmpty(), Failure.INVALID_ADDRESS)
            requireNode(uri.rawUserInfo == null && uri.rawQuery == null && uri.rawFragment == null,
                Failure.INVALID_ADDRESS)
            requireNode(uri.rawPath in setOf("", "/") && (uri.port == -1 || uri.port in 1..65535),
                Failure.INVALID_ADDRESS)
            requireNode(scheme == "https" || host in setOf("127.0.0.1", "[::1]"), Failure.INVALID_ADDRESS)
            val defaultPort = if (scheme == "https") 443 else 80
            val port = if (uri.port == -1 || uri.port == defaultPort) "" else ":${uri.port}"
            return NodeAddress("$scheme://$host$port")
        }
    }
}

/** The pattern of the form, written once: a path that is matched as a whole is built from it. */
internal const val ID_PATTERN = "[a-z0-9][a-z0-9-]{0,39}"

/**
 * The form of the id of an org, a team, a unit, a device, a plugin or an account: what is built into a path and what is taken from an answer as an id. It is public so that the app module
 * checks its own ids (an account, an org, a team) against the same form instead of a copy of it.
 */
val ID_FORM = Regex(ID_PATTERN)

/** The pattern of the form of the name a talk is with (an agent), written once: the path of a conversation and its read mark is matched as a whole against it, and a message's `to` is checked by it. */
internal const val TALK_WITH_PATTERN = "[A-Za-z0-9][A-Za-z0-9_-]{0,119}"

/** An id this client is about to build into a path; another form is an input it refuses. */
internal fun pathId(value: String): String {
    requireNode(value.matches(ID_FORM), Failure.INVALID_INPUT)
    return value
}

/** An id the node's answer carries; another form refuses the answer. */
internal fun nodeId(value: String): String {
    requireNode(value.matches(ID_FORM))
    return value
}
