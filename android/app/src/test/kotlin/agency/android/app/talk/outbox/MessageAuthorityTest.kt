package agency.android.app.talk.outbox

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.talk.MessageSendResult
import java.io.IOException
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test

@org.junit.Ignore("Criteria precede authority failure handling")
class MessageAuthorityTest {
    @Test fun `unreachable authority read schedules retry without POST and later delivers`() = runTest {
        for (failure in listOf(IOException("private"), NodeFailure(Failure.TRANSPORT))) {
            val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
            val entry = f.material.entry()
            f.delivery.keep(entry)
            f.authority = { throw failure }
            assertTrue(f.delivery.advance())
            assertTrue(f.sent.isEmpty())
            assertEquals(f.now + 5_000, f.delivery.wakeAt())
            assertEquals(entry.document, f.delivery.entries().single().document)
            f.now += 5_000; f.authority = { true }; f.onSend = { MessageSendResult.Accepted }
            assertTrue(f.delivery.advance())
            assertEquals(listOf(entry.document), f.sent)
        }
    }

    @Test fun `expired admission during authority read pauses without POST until admitted again`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry)
        f.authority = { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertTrue(f.delivery.advance())
        assertTrue(f.sent.isEmpty())
        assertEquals(MessagePhase.SIGN_IN, f.delivery.entries().single().phase)
        assertFalse(f.delivery.advance())
        f.authority = { true }; f.delivery.signedIn()
        assertTrue(f.delivery.advance())
        assertEquals(listOf(entry.document), f.sent)
    }

    @Test fun `malformed authority answers retain an unexpected row and never POST`() = runTest {
        val f = DeliveryFixture(StandardTestDispatcher(testScheduler))
        val entry = f.material.entry()
        f.delivery.keep(entry)
        f.authority = { throw NodeFailure(Failure.INVALID_RESPONSE) }
        assertTrue(f.delivery.advance())
        assertTrue(f.sent.isEmpty())
        assertEquals(MessagePhase.UNEXPECTED, f.delivery.entries().single().phase)
        assertFalse(f.delivery.advance())
    }
}
