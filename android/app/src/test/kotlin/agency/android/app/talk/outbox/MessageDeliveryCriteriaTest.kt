package agency.android.app.talk.outbox

import agency.android.client.talk.MessageSendResult
import java.nio.file.Files
import java.time.Clock
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test

class MessageDeliveryCriteriaTest {
    @Test fun `retention precedes every POST and acceptance removes only that message`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val first = f.material.entry()
        val second = f.material.entry(id = "1123456789abcdef0123456789abcdef")
        f.delivery.keep(first); f.delivery.keep(second)
        f.onSend = { entry ->
            assertTrue(f.store.read(f.material.scope).entries.contains(entry))
            MessageSendResult.Accepted
        }
        assertTrue(f.delivery.advance())
        assertEquals(listOf(first.document), f.sent)
        assertEquals(listOf(second), f.delivery.entries())
    }

    @Test fun `an accepted message is let go of by the store and kept in memory until its copy is settled`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry)
        f.onSend = { MessageSendResult.Retryable() }
        assertTrue(f.delivery.advance())
        assertTrue(f.delivery.taken().isEmpty())
        f.now += 5_000
        f.onSend = { MessageSendResult.Accepted }
        assertTrue(f.delivery.advance())
        assertTrue(f.delivery.entries().isEmpty())
        assertTrue(f.store.read(f.material.scope).entries.isEmpty())
        // It is as it was first kept: the try before it is no part of how it stands.
        val taken = f.delivery.taken().single()
        assertEquals(listOf(entry.document, entry.document), f.sent)
        assertEquals(entry, taken)
        f.delivery.settleTaken { false }
        assertEquals(1, f.delivery.taken().size)
        f.delivery.settleTaken { it.document == entry.document }
        assertTrue(f.delivery.taken().isEmpty())
    }

    @Test fun `a message the node refused or did not answer is not taken`() = runTest {
        for (result in listOf(MessageSendResult.Refused(403), MessageSendResult.Unexpected(502), MessageSendResult.Retryable(), MessageSendResult.SignInRequired)) {
            val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
            f.delivery.keep(f.material.entry())
            f.onSend = { result }
            assertTrue(f.delivery.advance())
            assertTrue("$result", f.delivery.taken().isEmpty())
        }
    }

    @Test fun `backoff and Retry-After keep the exact signed message until due`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry)
        f.onSend = { MessageSendResult.Retryable(60) }
        assertTrue(f.delivery.advance())
        assertEquals(f.now + 60_000, f.delivery.wakeAt())
        assertFalse(f.delivery.advance())
        f.now += 60_000
        f.onSend = { MessageSendResult.Retryable() }
        assertTrue(f.delivery.advance())
        assertEquals(f.now + 15_000, f.delivery.wakeAt())
        assertEquals(listOf(entry.document, entry.document), f.sent)
        assertEquals(2, f.delivery.entries().single().attempts)
    }

    @Test fun `the hour stops automatic delivery but explicit retry uses the same old signature`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry)
        f.now += 3_600_000
        assertFalse(f.delivery.advance())
        assertEquals(MessagePhase.STOPPED, f.delivery.entries().single().phase)
        assertNull(f.delivery.wakeAt())
        assertTrue(f.delivery.retry(entry.document))
        assertEquals(listOf(entry.document), f.sent)
        assertEquals(MessagePhase.STOPPED, f.delivery.entries().single().phase)
        assertFalse(f.delivery.advance())
    }

    @Test fun `sign-in pauses the whole queue and resumes the same documents after admission`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val first = f.material.entry()
        val second = f.material.entry(id = "1123456789abcdef0123456789abcdef")
        f.delivery.keep(first); f.delivery.keep(second)
        f.onSend = { MessageSendResult.SignInRequired }
        assertTrue(f.delivery.advance())
        assertFalse(f.delivery.advance())
        assertEquals(f.now + 3_600_000, f.delivery.wakeAt())
        assertEquals(0, f.delivery.entries().first().attempts)
        f.delivery = f.open()
        assertFalse(f.delivery.advance())
        f.onSend = { MessageSendResult.Accepted }
        f.delivery.signedIn()
        assertTrue(f.delivery.advance())
        assertEquals(listOf(first.document, first.document), f.sent)
        assertEquals(listOf(second.document), f.delivery.entries().map { it.document })
    }

    @Test fun `refusal and unexpected answers remain and never use the stopped retry action`() = runTest {
        for (result in listOf(MessageSendResult.Refused(403), MessageSendResult.Unexpected(302))) {
            val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
            val entry = f.material.entry()
            f.delivery.keep(entry); f.onSend = { result }
            assertTrue(f.delivery.advance())
            assertFalse(f.delivery.advance())
            assertFalse(f.delivery.retry(entry.document))
            assertEquals(1, f.sent.size)
            assertEquals(if (result is MessageSendResult.Refused) MessagePhase.REFUSED
                else MessagePhase.UNEXPECTED, f.delivery.entries().single().phase)
            assertEquals(entry.document, f.delivery.entries().single().document)
        }
    }

    @Test fun `discard survives reopening and never sends the discarded message`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry); f.delivery.discard(entry.document)
        f.delivery = f.open()
        assertFalse(f.delivery.advance())
        assertFalse(f.delivery.retry(entry.document))
        assertTrue(f.delivery.entries().isEmpty())
        assertTrue(f.sent.isEmpty())
    }

    @Test fun `an obsolete revision cannot restore another writer's discard`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.delivery.keep(f.material.entry())
        f.store.write(f.store.read(f.material.scope), emptyList())
        unavailable { f.delivery.advance() }
        assertTrue(f.sent.isEmpty())
        assertTrue(f.store.read(f.material.scope).entries.isEmpty())
    }

    @Test fun `retirement and session replacement refuse old work before retaining or sending`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.store.removeHome(f.material.scope.origin)
        unavailable { f.delivery.keep(f.material.entry()) }
        assertTrue(f.sent.isEmpty())
        assertTrue(f.store.read(f.material.scope).entries.isEmpty())
        val g = DeliveryFixture(StandardTestDispatcher(testScheduler))
        g.delivery.keep(g.material.entry()); g.current = false
        unavailable { g.delivery.advance() }
        assertTrue(g.sent.isEmpty())
    }

    @Test fun `authority is checked anew and expiry is checked after that read`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.delivery.keep(f.material.entry()); f.authority = { false }
        assertFalse(f.delivery.advance()); assertTrue(f.sent.isEmpty())
        f.authority = { f.now += 3_600_000; true }
        assertFalse(f.delivery.advance()); assertTrue(f.sent.isEmpty())
        assertEquals(MessagePhase.STOPPED, f.delivery.entries().single().phase)
    }

    @Test fun `failed retention cannot send and indeterminate commit is reconciled by exact contents`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.failBefore = true
        unavailable { f.delivery.keep(f.material.entry()) }
        unavailable { f.delivery.advance() }
        assertTrue(f.sent.isEmpty())
        val g = DeliveryFixture(StandardTestDispatcher(testScheduler))
        g.failAfter = true
        val entry = g.material.entry()
        g.delivery.keep(entry)
        assertEquals(listOf(entry), g.delivery.entries())
        g.failAfter = false
        assertTrue(g.delivery.advance())
        assertEquals(listOf(entry.document), g.sent)
    }

    @Test fun `a session closed during POST cannot write its late completion`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.delivery.keep(f.material.entry())
        f.onSend = { f.current = false; MessageSendResult.Accepted }
        unavailable { f.delivery.advance() }
        assertEquals(1, f.store.read(f.material.scope).entries.size)
    }

    @Test fun `the expiry wakes before a longer retry delay and expired sign-in never auto sends`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.delivery.keep(f.material.entry())
        f.now += 3_599_000
        f.onSend = { MessageSendResult.Retryable(Long.MAX_VALUE) }
        assertTrue(f.delivery.advance())
        assertEquals(f.now + 1_000, f.delivery.wakeAt())
        val g = DeliveryFixture(StandardTestDispatcher(testScheduler))
        g.delivery.keep(g.material.entry()); g.onSend = { MessageSendResult.SignInRequired }
        g.delivery.advance(); g.now += 3_600_000; g.delivery.signedIn()
        assertFalse(g.delivery.advance())
        assertEquals(MessagePhase.STOPPED, g.delivery.entries().single().phase)
    }
}

internal suspend fun unavailable(action: suspend () -> Any?) {
    try { action(); fail("Expected unavailable") }
    catch (_: MessageStoreUnavailable) { }
}

internal class DeliveryFixture(private val dispatcher: CoroutineDispatcher) {
    val material = MessageStoreFixture()
    private val directory = Files.createTempDirectory("message-delivery").toFile().apply { deleteOnExit() }
    private val files = FileMessageStore(directory) { }
    var now = Instant.parse("2026-12-04T00:00:00Z").toEpochMilli()
    var current = true
    var failBefore = false
    var refuseWrite = false
    var failAfter = false
    var afterWrite: ((List<KeptMessage>) -> Unit)? = null
    var sent: List<String> = emptyList()
    var authority: suspend () -> Boolean = { true }
    var onSend: suspend (KeptMessage) -> MessageSendResult = { MessageSendResult.Retryable() }
    val store = object : MessageStore {
        override fun read(scope: agency.android.app.enrollment.KeyScope) = files.read(scope)
        override fun write(previous: MessageSnapshot, entries: List<KeptMessage>): MessageSnapshot? {
            if (failBefore) throw MessageStoreUnavailable()
            if (refuseWrite) return null
            val result = files.write(previous, entries)
            afterWrite?.invoke(entries)
            if (failAfter) throw MessageStoreUnavailable()
            return result
        }
        override fun inspectHome(origin: String) = files.inspectHome(origin)
        override fun removeHome(origin: String) = files.removeHome(origin)
    }
    var delivery = open()
    fun open() = MessageDelivery(store.read(material.scope), store, { current }, { authority() }, {
        sent = sent + it.document
        onSend(it)
    }, object : Clock() {
        override fun getZone(): ZoneId = ZoneOffset.UTC
        override fun withZone(zone: ZoneId): Clock = this
        override fun instant(): Instant = Instant.ofEpochMilli(now)
    }, dispatcher)
}
