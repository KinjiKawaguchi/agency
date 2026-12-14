package agency.android.client.node

import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL

/** `retryAfterSeconds`: the wait the node asked for in its `Retry-After` header, when it gave whole seconds (at most an hour of it). */
internal data class NodeResponse(val status: Int, val body: String, val retryAfterSeconds: Long? = null)
internal enum class HttpMethod { GET, POST, PUT, DELETE }

internal fun interface NodeTransport {
    /** A GET (no body) or a POST (a body). */
    fun exchange(path: String, headers: Map<String, String>, body: String?): NodeResponse

    /**
     * A request with a method of its own. A write (POST, PUT, DELETE) goes only to a method and a path that `WRITE_ROUTES` names, a PUT and a POST with a body and a DELETE with none; a
     * transport that does not send PUT and DELETE refuses before anything is sent.
     */
    fun send(method: HttpMethod, path: String, headers: Map<String, String>, body: String?): NodeResponse = when (method) {
        HttpMethod.GET, HttpMethod.POST -> exchange(path, headers, body)
        HttpMethod.PUT, HttpMethod.DELETE -> throw NodeFailure(Failure.REJECTED)
    }

    /** A GET whose answer is bytes, not text, of at most [most]: a transport that does not read bytes refuses, so that nothing is read as text and taken for them. */
    fun bytes(path: String, headers: Map<String, String>, most: Int): NodeBytes = throw NodeFailure(Failure.REJECTED)
}

/** What a read of bytes was answered: the status, and the body exactly as the node sent it. */
internal class NodeBytes(val status: Int, val body: ByteArray)

/** Blocking I/O for the app's I/O dispatcher. Redirects are refused, and a write is sent only to a method and a path of `WRITE_ROUTES`. */
internal class HttpNodeTransport(private val address: NodeAddress) : NodeTransport {
    override fun exchange(path: String, headers: Map<String, String>, body: String?): NodeResponse =
        send(if (body == null) HttpMethod.GET else HttpMethod.POST, path, headers, body)

    override fun send(method: HttpMethod, path: String, headers: Map<String, String>, body: String?): NodeResponse {
        // Checked before a connection is opened: nothing of a write is sent unless its method and path are a line of `WRITE_ROUTES`, and the origin is never the path's to name.
        requireSendable(method, path, body)
        val connection = URL(address.origin + path).openConnection() as HttpURLConnection
        try {
            connection.instanceFollowRedirects = false
            connection.useCaches = false
            connection.connectTimeout = 10_000
            connection.readTimeout = 10_000
            connection.requestMethod = method.name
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

    override fun bytes(path: String, headers: Map<String, String>, most: Int): NodeBytes {
        requireSendable(HttpMethod.GET, path, null)
        val connection = URL(address.origin + path).openConnection() as HttpURLConnection
        try {
            connection.instanceFollowRedirects = false
            connection.useCaches = false
            connection.connectTimeout = 10_000
            connection.readTimeout = 10_000
            connection.requestMethod = HttpMethod.GET.name
            headers.forEach { (name, value) -> connection.setRequestProperty(name, value) }
            connection.setRequestProperty("Accept", "application/octet-stream")
            val status = connection.responseCode
            if (status !in 200..299) return NodeBytes(status, ByteArray(0))
            return NodeBytes(status, connection.inputStream.use { readAtMost(it, most) })
        } catch (failure: NodeFailure) {
            throw failure
        } catch (_: Exception) {
            throw NodeFailure(Failure.TRANSPORT)
        } finally {
            connection.disconnect()
        }
    }

    /** The bytes of a stream, all of them: more than [most] is a failure and never a shorter body. */
    private fun readAtMost(input: InputStream, most: Int): ByteArray {
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            requireNode(output.size() + count <= most)
            output.write(buffer, 0, count)
        }
        return output.toByteArray()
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
