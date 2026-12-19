package agency.android.inbox.item.explanation

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertThrows
import org.junit.Test

/**
 * The UDP sink of a place never has the number of one of its TCP sinks, whatever number the system gives it first (agency#4566): the web view sends UDP to the number of a TCP sink too (a
 * WebTransport session is QUIC to it), and those datagrams must not be counted as the hits of a UDP row on a place's control rows.
 */
class SinksPortsTest {
    private val loopback = InetAddress.getByAddress(byteArrayOf(127, 0, 0, 1))

    /** A system that gives, first, the number of a TCP sink: the collision of the two numbers, which a random choice makes only now and then. */
    private fun collidingFirst(): (InetAddress, Set<Int>) -> DatagramSocket {
        var asked = 0
        return { address, taken -> if (asked++ == 0) DatagramSocket(taken.first(), address) else DatagramSocket(0, address) }
    }

    private fun send(to: Int, text: String) = DatagramSocket().use { it.send(DatagramPacket(text.toByteArray(), text.length, loopback, to)) }

    private fun waitFor(what: String, limitMs: Long = 2000, done: () -> Boolean) {
        val end = System.currentTimeMillis() + limitMs
        while (!done() && System.currentTimeMillis() < end) Thread.sleep(10)
        check(done()) { what }
    }

    @Test fun theUdpSinkDoesNotTakeTheNumberOfATcpSinkThatTheSystemGavePicksFirst() {
        Sinks(loopback, collidingFirst()).use { sinks ->
            assertNotEquals(sinks.httpPort, sinks.udpPort)
            assertNotEquals(sinks.quietPort, sinks.udpPort)
        }
    }

    @Test fun datagramsToTheNumberOfATcpSinkAreNoHitOfTheUdpSink() {
        Sinks(loopback, collidingFirst()).use { sinks ->
            send(sinks.httpPort, "quic")
            send(sinks.quietPort, "quic")
            send(sinks.udpPort, "stun")
            waitFor("the datagram to the UDP sink was not counted") { sinks.udp.get() >= 1 }
            Thread.sleep(300)
            assertEquals("only the datagram to the UDP sink counts", 1, sinks.udp.get())
        }
    }

    @Test fun aSystemThatOnlyGivesATcpNumberIsRefusedAndNotUsed() {
        val always = { address: InetAddress, taken: Set<Int> -> DatagramSocket(taken.first(), address) }
        assertThrows(IllegalStateException::class.java) { Sinks(loopback, always).close() }
    }
}
