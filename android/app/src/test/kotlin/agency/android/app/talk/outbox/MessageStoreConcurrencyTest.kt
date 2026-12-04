package agency.android.app.talk.outbox

import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit.MILLISECONDS
import java.util.concurrent.TimeUnit.SECONDS
import java.util.concurrent.TimeoutException
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class MessageStoreConcurrencyTest {
    @get:Rule val temporary = TemporaryFolder()
    private val fixture = MessageStoreFixture()
    private val scope get() = fixture.scope

    @Test fun readWaitsForTheDurableWriteAcrossInstances() = interleaved("read")
    @Test fun writeWaitsThenRejectsTheSupersededRevision() = interleaved("write")
    @Test fun disconnectWaitsThenRemovesTheWholeWrittenQueue() = interleaved("disconnect")

    private fun interleaved(operation: String) {
        val directory = temporary.newFolder()
        val store = FileMessageStore(directory, syncDirectory = {})
        val ticket = store.read(scope)
        val entry = fixture.entry()
        val syncing = CountDownLatch(1)
        val release = CountDownLatch(1)
        val started = CountDownLatch(1)
        val slow = FileMessageStore(directory, syncFile = {
            syncing.countDown()
            check(release.await(5, SECONDS))
            it.fd.sync()
        }, syncDirectory = {})
        val executor = Executors.newFixedThreadPool(2)
        try {
            val first = executor.submit<MessageSnapshot?> { slow.write(ticket, listOf(entry)) }
            assertTrue(syncing.await(5, SECONDS))
            val second = executor.submit<Any?> {
                started.countDown()
                when (operation) {
                    "read" -> store.read(scope)
                    "write" -> store.write(ticket, emptyList())
                    else -> store.removeHome(scope.origin)
                }
            }
            assertTrue(started.await(5, SECONDS))
            assertThrows(TimeoutException::class.java) { second.get(200, MILLISECONDS) }
            release.countDown()
            assertNotNull(first.get(5, SECONDS))
            val result = second.get(5, SECONDS)
            if (operation == "write") assertNull(result)
            assertEquals(if (operation == "disconnect") emptyList() else listOf(entry), store.read(scope).entries)
        } finally { release.countDown(); executor.shutdownNow(); executor.awaitTermination(5, SECONDS) }
    }
}
