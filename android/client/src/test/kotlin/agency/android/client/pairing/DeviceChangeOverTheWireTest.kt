package agency.android.client.pairing

import agency.android.client.node.*
import agency.android.client.release
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CopyOnWriteArrayList
import org.junit.Assert.*
import org.junit.Test

/**
 * What a signed device change comes to over a real connection to a local server, on both sides of the write: a connection that ends before the request is sent is a failure (nothing was sent),
 * and one that ends after the whole request was read, with no answer, is not known (the node may have written it). The change is a demo document, never one that was signed by a key.
 */
class DeviceChangeOverTheWireTest {
    private val change = """{"body":{"account":"alice","at":"2026-12-10T09:00:00Z","op":"remove","device":"d-demo","org":"acme"},"signer":"d-demo2","signature":"demo"}"""

    /** A server that answers the session and then does what [onChange] says with the change's connection, and counts the changes whose bytes it read in full. */
    private class Server(private val onChange: (Socket) -> Unit) : AutoCloseable {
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
            onChange(connection)
        }

        override fun close() = socket.close()
    }

    private fun client(port: Int) = NodeClient(NodeAddress.parse("http://127.0.0.1:$port"), release).deviceChanges()

    @Test fun aChangeWhoseWholeRequestWasReadAndWhoseConnectionEndedWithNoAnswerIsNotKnownAndIsSentOnce() {
        Server { it.close() }.use { server ->
            assertEquals(DeviceChangeResult.NotKnown, client(server.port).send(change))
            assertEquals("the node read the whole change, once", listOf(change), server.bodiesRead.toList())
        }
    }

    @Test fun anAnswerThatIsNotJsonIsNotKnownToo() {
        Server { connection ->
            connection.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot json!".toByteArray())
            connection.close()
        }.use { server ->
            assertEquals(DeviceChangeResult.NotKnown, client(server.port).send(change))
            assertEquals("a change that may have gone out is not sent again", listOf(change), server.bodiesRead.toList())
        }
    }

    @Test fun aNodeThatCannotBeReachedIsAFailureAndNothingIsSent() {
        val port = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { it.localPort }
        assertEquals(DeviceChangeResult.Failed(Failure.TRANSPORT), client(port).send(change))
    }
}
