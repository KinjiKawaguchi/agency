package agency.android.inbox.item.explanation.page

import java.net.ServerSocket
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import org.junit.After
import org.junit.Assert.*
import org.junit.Test

/** The one deadline of a page's libraries: the node answers them one after another, and a node that is slow, or silent, must not hold the page. */
class LibraryDeadlineTest {
    private val executor = Executors.newSingleThreadExecutor()
    private val servers = mutableListOf<ServerSocket>()

    @After fun stop() {
        executor.shutdownNow()
        servers.forEach { it.close() }
    }

    private fun ref(name: String) = LibraryRef(LibraryAddress("https://unpkg.com/$name@1.0.0/a.js", LibraryKind.SCRIPT), null)

    /** A node that answers a request one byte at a time, [pauseMs] apart, for the whole of [body]; the address of its library is the one the source below asks. */
    private fun slowNode(body: ByteArray, pauseMs: Long): String {
        val server = ServerSocket(0).also { servers += it }
        Thread {
            while (!server.isClosed) {
                val connection = try { server.accept() } catch (_: java.io.IOException) { return@Thread }
                Thread {
                    try {
                        connection.getInputStream().bufferedReader().readLine()
                        val out = connection.getOutputStream()
                        out.write("HTTP/1.1 200 OK\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n".toByteArray())
                        out.flush()
                        for (byte in body) { out.write(byte.toInt()); out.flush(); Thread.sleep(pauseMs) }
                    } catch (_: Exception) {
                        // The reader gave up.
                    } finally {
                        connection.close()
                    }
                }.start()
            }
        }.start()
        return "http://127.0.0.1:${server.localPort}/lib"
    }

    private fun overTheWire(slowUrl: String, fastNames: Set<String>) = LibrarySource { url ->
        if (url.contains("slow")) URL(slowUrl).openStream().use { it.readBytes() } else if (fastNames.any(url::contains)) "var ok = 1".toByteArray() else null
    }

    @Test fun librariesHadBeforeTheDeadlineAreAllGivenInTheOrderTheyWereNamed() {
        val refs = listOf(ref("a"), ref("b"), ref("c"))
        val result = loadLibrariesWithin(refs, LibrarySource { "var x = 1".toByteArray() }, executor, waitMs = 5_000)
        assertEquals(refs.map { it.address.url }, result.map { it.url })
    }

    @Test fun aNodeThatAnswersOneByteAtATimeDoesNotHoldThePageAndWhatWasHadStays() {
        val url = slowNode(ByteArray(400) { 'a'.code.toByte() }, pauseMs = 100)
        val refs = listOf(ref("fast"), ref("slow"), ref("fast-after"))
        val started = System.nanoTime()
        val result = loadLibrariesWithin(refs, overTheWire(url, setOf("fast")), executor, waitMs = 600)
        val tookMs = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - started)
        assertEquals(listOf(refs[0].address.url), result.map { it.url })
        assertTrue("the wait ended with the deadline, not with the node: $tookMs ms", tookMs in 500..5_000)
    }

    @Test fun aLibraryThatArrivesAfterTheDeadlineIsNeverUsedAndNoLaterOneIsAsked() {
        val release = CountDownLatch(1)
        val asked = AtomicInteger(0)
        val refs = listOf(ref("late"), ref("after"))
        val source = LibrarySource { url ->
            asked.incrementAndGet()
            if (url.contains("late")) {
                // A read that does not stop when the reader is interrupted, as a read of a socket does not.
                while (release.count > 0) { try { release.await() } catch (_: InterruptedException) { /* keeps waiting */ } }
            }
            "var late = 1".toByteArray()
        }
        val result = loadLibrariesWithin(refs, source, executor, waitMs = 200)
        assertEquals(emptyList<PageLibrary>(), result)
        release.countDown()
        executor.shutdown()
        assertTrue(executor.awaitTermination(5, TimeUnit.SECONDS))
        assertEquals("the library that arrived late was the only one asked for", 1, asked.get())
        assertEquals(emptyList<PageLibrary>(), result)
    }

    @Test fun theReadingIsInterruptedWhenTheTimeIsUp() {
        val interrupted = CountDownLatch(1)
        val source = LibrarySource { _ ->
            try { Thread.sleep(60_000) } catch (_: InterruptedException) { interrupted.countDown() }
            null
        }
        assertEquals(emptyList<PageLibrary>(), loadLibrariesWithin(listOf(ref("stuck")), source, executor, waitMs = 200))
        assertTrue("the reader was told to stop", interrupted.await(5, TimeUnit.SECONDS))
    }

    @Test fun aReaderThatFailsLeavesWhatWasHadAndTheDeadlineIsNotWaitedFor() {
        val refs = listOf(ref("a"), ref("b"))
        val source = LibrarySource { url -> if (url.contains("b")) throw InterruptedException("stopped") else "var a = 1".toByteArray() }
        val started = System.nanoTime()
        val result = loadLibrariesWithin(refs, source, executor, waitMs = 10_000)
        assertEquals(listOf(refs[0].address.url), result.map { it.url })
        assertTrue(TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - started) < 5_000)
    }

    @Test fun allTheLibrariesTogetherGetEightSecondsAndThatIsLessThanThePageGetsToBeDrawn() {
        assertEquals(8_000L, LIBRARIES_WAIT_MS)
        assertTrue(LIBRARIES_WAIT_MS < DRAW_WAIT_MS)
    }

    @Test fun noLibraryNamedAsksNoOneAndWaitsForNothing() {
        var asked = 0
        assertEquals(emptyList<PageLibrary>(), loadLibrariesWithin(emptyList(), LibrarySource { asked += 1; null }, executor, waitMs = 10_000))
        assertEquals(0, asked)
    }
}
