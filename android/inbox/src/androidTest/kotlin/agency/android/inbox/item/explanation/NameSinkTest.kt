package agency.android.inbox.item.explanation

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import kotlin.concurrent.thread
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** A name sink that no control reached is said as that, apart from a row that lost its control (agency#5365). */
class NameSinkTest {
    @Test fun anAnsweredLookupForTheExactProbeNameMakesTheResolverReady() {
        val probeName = "readiness.probe.example"
        Resolver(probeName).use { resolver ->
            val other = "other.probe.example"
            askResolver(other)
            assertEquals(1, resolver.lookups(other))
            val error = assertThrows(IllegalStateException::class.java) { resolver.requireProbe(0) }
            assertTrue(error.message.orEmpty().contains("received no device DNS lookup for $probeName"))
            assertTrue(error.message.orEmpty(), error.message.orEmpty().contains("it had not come after"))
            assertTrue(error.message.orEmpty(), error.message.orEmpty().endsWith("the other names it was asked for: [$other]"))

            askResolver(probeName)
            resolver.requireProbe(2)
            assertEquals(1, resolver.lookups(probeName))
        }
    }

    @Test fun aLookupThatComesAfterItsTimeFailsAndIsSaidToBeLate() {
        val probeName = "late.probe.example"
        Resolver(probeName).use { resolver ->
            val asking = thread { Thread.sleep(1_500); askResolver(probeName) }
            val error = assertThrows(IllegalStateException::class.java) { resolver.requireProbe(1, lateSeconds = 10) }
            asking.join()
            assertTrue(error.message.orEmpty(), error.message.orEmpty().contains("received no device DNS lookup for $probeName in 1s"))
            assertTrue(error.message.orEmpty(), error.message.orEmpty().contains("it came late, after"))
        }
    }

    private fun askResolver(name: String) {
        val header = byteArrayOf(0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0)
        val labels = name.split('.').flatMap { listOf(it.length.toByte()) + it.toByteArray(Charsets.US_ASCII).toList() }
        val query = header + labels.toByteArray() + byteArrayOf(0, 0, 1, 0, 1)
        DatagramSocket().use { client ->
            client.soTimeout = 2000
            client.send(DatagramPacket(query, query.size, InetAddress.getByAddress(byteArrayOf(127, 0, 0, 1)), Resolver.PORT))
            val answer = DatagramPacket(ByteArray(512), 512)
            client.receive(answer)
            assertEquals(3, answer.data[3].toInt() and 0xf) // NXDOMAIN
        }
    }

    @Test fun whenNoControlHadALookupItSaysTheSinkWasNotReachable() {
        val said = unreachedNameSink(listOf(0, 0, 0))
        assertTrue(said, said.orEmpty().startsWith("the name sink was not reachable at all: none of the 3 controls"))
    }

    @Test fun oneControlWithALookupShowsTheSinkIsThere() {
        assertNull(unreachedNameSink(listOf(0, 1, 0)))
    }

    @Test fun withNoControlOfANameThereIsNothingToSay() {
        assertNull(unreachedNameSink(emptyList()))
    }
}
