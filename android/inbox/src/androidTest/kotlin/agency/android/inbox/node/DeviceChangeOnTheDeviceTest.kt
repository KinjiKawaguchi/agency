package agency.android.inbox.node

import agency.android.client.node.AppRelease
import agency.android.client.node.NodeAddress
import agency.android.client.node.NodeClient
import agency.android.client.pairing.DeviceChangeResult
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CopyOnWriteArrayList
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * A signed device change to a node that reads the whole request and closes the connection with no answer, over the HTTP client of the device (agency#4440). The same case runs on the JVM
 * in `DeviceChangeOverTheWireTest`, where the client under it is the JDK's; Android's has its own rules for a connection that drops, and a change the node may have written must not be
 * sent a second time by them. The answer must be unknown, and the node must have read the change exactly once. The change is a demo document, never one that was signed by a key.
 */
@RunWith(AndroidJUnit4::class)
class DeviceChangeOnTheDeviceTest {
    private val change = """{"body":{"account":"alice","at":"2026-12-10T09:00:00Z","op":"remove","device":"d-demo","org":"acme"},"signer":"d-demo2","signature":"demo"}"""

    /** A server that answers the session, reads each change in full, counts it, and ends its connection with no answer. */
    private class Server : AutoCloseable {
        private val socket = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1"))
        val bodiesRead = CopyOnWriteArrayList<String>()
        val port get() = socket.localPort

        init {
            Thread {
                try {
                    while (true) {
                        val connection = socket.accept()
                        Thread { handle(connection) }.apply { isDaemon = true }.start()
                    }
                } catch (_: Exception) {}
            }.apply { isDaemon = true }.start()
        }

        private fun handle(connection: Socket) {
            val input = connection.getInputStream()
            val head = StringBuilder()
            while (!head.endsWith("\r\n\r\n")) head.append(input.read().also { if (it < 0) return }.toChar())
            if (head.startsWith("GET /api/session")) {
                val body = """{"writeToken":"fixture-token"}"""
                connection.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: ${body.length}\r\nConnection: close\r\n\r\n$body".toByteArray())
                connection.close()
                return
            }
            val length = Regex("(?i)content-length: (\\d+)").find(head)?.groupValues?.get(1)?.toInt() ?: 0
            bodiesRead += String(input.readNBytes(length), Charsets.UTF_8)
            connection.close()
        }

        override fun close() = socket.close()
    }

    @Test fun aChangeWhoseWholeRequestWasReadAndWhoseConnectionEndedWithNoAnswerIsNotKnownAndWasReadOnce() {
        Server().use { server ->
            val node = NodeClient(NodeAddress.parse("http://127.0.0.1:${server.port}"), AppRelease("0.1.0", "1"))
            assertEquals(DeviceChangeResult.NotKnown, node.deviceChanges().send(change))
            // A second send by the client's own rules would come after its first one ended; the node is given the time a retry would take.
            Thread.sleep(1_000)
            assertEquals("the node read the whole change, once", listOf(change), server.bodiesRead.toList())
        }
    }
}
