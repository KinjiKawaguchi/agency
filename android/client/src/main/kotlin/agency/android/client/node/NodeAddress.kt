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

internal fun pathId(value: String): String {
    requireNode(value.matches(Regex("[a-z0-9][a-z0-9-]{0,39}")), Failure.INVALID_INPUT)
    return value
}
