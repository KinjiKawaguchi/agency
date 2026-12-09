package agency.android.app.desk

import agency.android.client.node.*
import agency.android.client.talk.ConversationClient
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread

/** Disposable node on the test port range; no credentials or live-node data. */
internal class TalkTestNode : AutoCloseable {
    private val server = (4700..4799).firstNotNullOfOrNull { port ->
        try { ServerSocket(port, 8, InetAddress.getByName("127.0.0.1")) }
        catch (_: java.net.BindException) { null }
    } ?: error("No test port is available")
    @Volatile var guest = false
    private val worker = thread(name = "talk-test-node", isDaemon = true) {
        while (!server.isClosed) try {
            server.accept().use { socket ->
                socket.soTimeout = 3_000
                val reader = socket.getInputStream().bufferedReader()
                val path = reader.readLine().split(' ')[1]
                while (!reader.readLine().isNullOrEmpty()) { /* Consume headers without retaining them. */ }
                val body = response(path).toByteArray()
                socket.getOutputStream().apply {
                    write("HTTP/1.1 200 OK\r\nContent-Length: ${body.size}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n".toByteArray())
                    write(body); flush()
                }
            }
        } catch (error: java.io.IOException) { if (!server.isClosed) throw error }
    }

    private fun response(path: String) = when (path) {
        "/api/about" -> """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":["agentMessages","conversationUnread","conversationSearch"],"node":"0.8.0"}"""
        "/api/me" -> """{"account":{"id":"alice","label":"Alice"},"orgs":[],"rootChanges":[]${if (guest) ",\"guest\":null" else ""}}"""
        "/api/session" -> """{"writeToken":"test-write-token","now":"2026-01-01T00:00:00Z"}"""
        else -> """{"agents":[],"unavailable":[]}"""
    }

    fun node(): NodeClient = NodeClient(NodeAddress.parse("http://127.0.0.1:${server.localPort}"), AppRelease("0.1.0", "1"))

    fun client(): ConversationClient = node().conversations()
    override fun close() { server.close(); worker.join(5_000); check(!worker.isAlive) }
}
