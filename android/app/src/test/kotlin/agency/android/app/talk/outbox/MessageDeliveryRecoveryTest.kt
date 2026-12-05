package agency.android.app.talk.outbox

import agency.android.client.talk.MessageSendResult
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test

class MessageDeliveryRecoveryTest {
    @Test fun `a refused compare-and-set cannot be mistaken for successful retention`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.refuseWrite = true
        unavailable { f.delivery.keep(f.material.entry()) }
        unavailable { f.delivery.advance() }
        assertTrue(f.sent.isEmpty())
        assertTrue(f.store.read(f.material.scope).entries.isEmpty())
    }

    @Test fun `an indeterminate write never adopts equal contents from a retired generation`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.afterWrite = { entries ->
            f.afterWrite = null
            f.store.removeHome(f.material.scope.origin)
            f.store.write(f.store.read(f.material.scope), entries)
            f.failAfter = true
        }
        unavailable { f.delivery.keep(f.material.entry()) }
        unavailable { f.delivery.advance() }
        assertTrue(f.sent.isEmpty())
    }

    @Test fun `an indeterminate write never adopts another writer's different contents`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.afterWrite = { entries ->
            f.afterWrite = null
            f.store.write(f.store.read(f.material.scope), entries.map { it.copy(agentLabel = "Another label") })
            f.failAfter = true
        }
        unavailable { f.delivery.keep(f.material.entry()) }
        unavailable { f.delivery.advance() }
        assertTrue(f.sent.isEmpty())
    }

    @Test fun `a lost acknowledgement removal leaves the controller stopped until reconciliation`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        f.delivery.keep(f.material.entry())
        f.onSend = { f.failBefore = true; MessageSendResult.Accepted }
        unavailable { f.delivery.advance() }
        f.failBefore = false
        unavailable { f.delivery.advance() }
        assertEquals(1, f.sent.size)
        assertEquals(1, f.store.read(f.material.scope).entries.size)
    }

    @Test fun `the sign-in pause is kept for other rows and for new messages too`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val first = f.material.entry()
        val second = f.material.entry(id = "1123456789abcdef0123456789abcdef")
        val third = f.material.entry(id = "2123456789abcdef0123456789abcdef")
        f.delivery.keep(first); f.delivery.keep(second)
        f.onSend = { MessageSendResult.SignInRequired }
        f.delivery.advance()
        assertEquals(listOf(MessagePhase.SIGN_IN, MessagePhase.SIGN_IN), f.delivery.entries().map { it.phase })
        f.delivery.keep(third)
        assertEquals(MessagePhase.SIGN_IN, f.delivery.entries().last().phase)
        f.delivery.discard(first.document)
        f.delivery = f.open()
        f.delivery.keep(f.material.entry(id = "3123456789abcdef0123456789abcdef"))
        assertEquals(MessagePhase.SIGN_IN, f.delivery.entries().last().phase)
        assertFalse(f.delivery.advance())
        assertEquals(1, f.sent.size)
    }
}
