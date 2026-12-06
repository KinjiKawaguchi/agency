package agency.android.app.talk.outbox

import agency.android.client.talk.MessageSendResult
import java.io.IOException
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test

@OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
class MessageDeliveryConcurrencyTest {
    @Test fun `discard waits for a running POST then prevents a later retry`() = runTest(timeout = 5.seconds) {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry)
        val entered = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        f.onSend = { entered.complete(Unit); release.await(); MessageSendResult.Retryable() }
        val send = async { f.delivery.advance() }
        runCurrent(); assertTrue(entered.isCompleted)
        entered.await()
        val discard = async { f.delivery.discard(entry.document) }
        runCurrent()
        assertFalse(discard.isCompleted)
        release.complete(Unit)
        assertTrue(send.await()); discard.await()
        assertTrue(f.delivery.entries().isEmpty())
        assertFalse(f.delivery.advance())
        assertEquals(1, f.sent.size)
    }

    @Test fun `concurrent wakeups dispatch only one due attempt`() = runTest(timeout = 5.seconds) {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.delivery.keep(f.material.entry())
        val entered = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        f.onSend = { entered.complete(Unit); release.await(); MessageSendResult.Retryable() }
        val first = async { f.delivery.advance() }
        runCurrent(); assertTrue(entered.isCompleted)
        entered.await()
        val second = async { f.delivery.advance() }
        runCurrent(); assertFalse(second.isCompleted)
        release.complete(Unit)
        assertTrue(first.await()); assertFalse(second.await())
        assertEquals(1, f.sent.size)
    }

    @Test fun `discard or session closure while authority is read cannot reach POST`() = runTest(timeout = 5.seconds) {
        for (retire in listOf(false, true)) {
            val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
            f.delivery.keep(f.material.entry())
            f.authority = {
                if (retire) f.store.removeHome(f.material.scope.origin)
                else f.store.write(f.store.read(f.material.scope), emptyList())
                true
            }
            unavailable { f.delivery.advance() }
            assertTrue(f.sent.isEmpty())
            assertTrue(f.store.read(f.material.scope).entries.isEmpty())
        }
    }

    @Test fun `cancellation propagates and leaves the same document for a new controller`() = runTest(timeout = 5.seconds) {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry)
        val entered = CompletableDeferred<Unit>()
        f.onSend = { entered.complete(Unit); CompletableDeferred<Unit>().await(); MessageSendResult.Accepted }
        val work = launch { f.delivery.advance() }
        runCurrent(); assertTrue(entered.isCompleted)
        entered.await(); work.cancelAndJoin()
        f.delivery = f.open()
        assertEquals(listOf(entry), f.delivery.entries())
        f.onSend = { MessageSendResult.Accepted }
        assertTrue(f.delivery.advance())
        assertEquals(listOf(entry.document, entry.document), f.sent)
    }

    @Test fun `transport exception is retryable without keeping its text`() = runTest(timeout = 5.seconds) {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.delivery.keep(f.material.entry())
        f.onSend = { throw IOException("private transport detail") }
        assertTrue(f.delivery.advance())
        assertEquals(MessagePhase.QUEUED, f.delivery.entries().single().phase)
        assertEquals(f.now + 5_000, f.delivery.wakeAt())
    }
}
