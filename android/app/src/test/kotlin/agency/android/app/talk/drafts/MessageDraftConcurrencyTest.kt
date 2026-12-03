package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.ConversationKey
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit.SECONDS
import java.util.concurrent.TimeUnit.MILLISECONDS
import java.util.concurrent.TimeoutException
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class MessageDraftConcurrencyTest {
    @get:Rule val temporary = TemporaryFolder()
    private val scope = DraftScope(KeyScope("https://example.test", "alice"), ConversationKey("acme", "app", "builder"))

    @Test fun readsCannotPruneAnInFlightWrite() = waitsForWrite("read")
    @Test fun competingWritesCannotUseTheSameRevision() = waitsForWrite("write")
    @Test fun disconnectCannotBeOvertakenByAnInFlightWrite() = waitsForWrite("disconnect")

    @Test fun readsCannotPruneAnInFlightReplacement() = waitsForWrite("read", recovery = true)

    private fun waitsForWrite(operation: String, recovery: Boolean = false) {
        val directory = File(temporary.root, "drafts")
        val store = FileMessageDraftStore(directory, syncDirectory = {})
        val ticket = store.read(scope)
        val replacement = if (recovery) unreadable(store, directory) else null
        val syncing = CountDownLatch(1)
        val release = CountDownLatch(1)
        val started = CountDownLatch(1)
        val slow = FileMessageDraftStore(directory, syncFile = {
            syncing.countDown()
            check(release.await(10, SECONDS))
            it.fd.sync()
        }, syncDirectory = {})
        val executor = Executors.newFixedThreadPool(2)
        try {
            val first = executor.submit<DraftSnapshot?> {
                if (replacement != null) slow.replaceUnreadable(replacement, "new") else slow.write(ticket, "new")
            }
            assertTrue(syncing.await(5, SECONDS))
            val second = executor.submit<Any?> {
                started.countDown()
                when (operation) {
                    "read" -> store.read(scope)
                    "write" -> store.write(ticket, "stale")
                    else -> store.removeHome(scope.owner.origin)
                }
            }
            assertTrue(started.await(5, SECONDS))
            assertThrows(TimeoutException::class.java) { second.get(200, MILLISECONDS) }
            release.countDown()
            assertNotNull(first.get(5, SECONDS))
            val result = second.get(5, SECONDS)
            if (operation == "write") assertNull(result)
            assertEquals(if (operation == "disconnect") "" else "new", store.read(scope).text)
        } finally { release.countDown(); executor.shutdownNow(); executor.awaitTermination(5, SECONDS) }
    }

    private fun unreadable(store: MessageDraftStore, directory: File): DraftReplacement {
        store.write(store.read(scope), "old")
        directory.listFiles()!!.single { it.extension == "json" }.writeText("unreadable")
        return assertThrows(DraftUnreadable::class.java) { store.read(scope) }.replacement
    }
}
