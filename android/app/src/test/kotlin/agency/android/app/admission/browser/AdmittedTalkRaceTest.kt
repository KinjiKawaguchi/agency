package agency.android.app.admission.browser

import agency.android.client.node.NodeFailure
import agency.android.client.talk.MessageSendResult
import java.util.concurrent.*
import org.junit.Assert.*
import org.junit.Test

class AdmittedTalkRaceTest {
    @Test fun renewingWhileHttpIsBlockedRejectsItsResultWithoutExpiringTheNewCredential() {
        for (result in listOf(MessageSendResult.Accepted, MessageSendResult.SignInRequired)) {
            val f = AdmittedTalkFixture(); val api = f.open()
            val arrived = CountDownLatch(1); val release = CountDownLatch(1)
            val executor = Executors.newSingleThreadExecutor()
            f.first.outcome = result
            f.first.before = { arrived.countDown(); check(release.await(5, TimeUnit.SECONDS)) }
            try {
                val pending = executor.submit<MessageSendResult> { api.send(talkSubmission()) }
                assertTrue(arrived.await(5, TimeUnit.SECONDS))
                f.install(FakeConversations("next"))
                release.countDown()
                val failure = assertThrows(ExecutionException::class.java) { pending.get(5, TimeUnit.SECONDS) }
                assertTrue(failure.cause is NodeFailure)
                assertEquals("fixture.next", f.store.read(f.address)?.token)
                assertSame(MessageSendResult.Accepted, api.send(talkSubmission()))
            } finally {
                release.countDown(); executor.shutdownNow()
                assertTrue(executor.awaitTermination(5, TimeUnit.SECONDS))
            }
        }
    }
}
