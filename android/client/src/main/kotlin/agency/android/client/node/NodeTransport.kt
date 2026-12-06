package agency.android.client.node

import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL

/** `retryAfterSeconds`: the wait the node asked for in its `Retry-After` header, when it gave whole seconds (at most an hour of it). */
internal data class NodeResponse(val status: Int, val body: String, val retryAfterSeconds: Long? = null)
internal fun interface NodeTransport {
    fun exchange(path: String, headers: Map<String, String>, body: String?): NodeResponse
}

/** Blocking I/O for the app's I/O dispatcher. Redirects are refused. */
internal class HttpNodeTransport(private val address: NodeAddress) : NodeTransport {
    override fun exchange(path: String, headers: Map<String, String>, body: String?): NodeResponse {
        val connection = URL(address.origin + path).openConnection() as HttpURLConnection
        try {
            connection.instanceFollowRedirects = false
            connection.useCaches = false
            connection.connectTimeout = 10_000
            connection.readTimeout = 10_000
            connection.requestMethod = if (body == null) "GET" else "POST"
            headers.forEach { (name, value) -> connection.setRequestProperty(name, value) }
            connection.setRequestProperty("Accept", "application/json")
            if (body != null) write(connection, body)
            val status = connection.responseCode
            // Keep the sign-in outcome, without following or reading the redirect's body.
            if (status in 300..399) return NodeResponse(status, "")
            val stream = if (status < 400) connection.inputStream else connection.errorStream
            return NodeResponse(status, stream?.use(::readBounded) ?: "", retryAfter(connection.getHeaderField("Retry-After")))
        } catch (failure: NodeFailure) {
            throw failure
        } catch (_: Exception) {
            throw NodeFailure(Failure.TRANSPORT)
        } finally {
            connection.disconnect()
        }
    }

    private fun write(connection: HttpURLConnection, body: String) {
        val bytes = body.toByteArray(Charsets.UTF_8)
        connection.doOutput = true
        connection.setRequestProperty("Content-Type", "application/json; charset=utf-8")
        connection.setFixedLengthStreamingMode(bytes.size)
        connection.outputStream.use { it.write(bytes) }
    }

    private fun readBounded(input: InputStream): String {
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            requireNode(output.size() + count <= 4 * 1024 * 1024)
            output.write(buffer, 0, count)
        }
        return output.toString("UTF-8")
    }
}

/** The node sends delta-seconds. Ignore dates/invalid values and cap the retry hint at one hour. */
private fun retryAfter(header: String?): Long? = header?.trim()
    ?.takeIf { it.matches(Regex("[0-9]{1,19}")) }?.toLongOrNull()?.coerceAtMost(3600)
