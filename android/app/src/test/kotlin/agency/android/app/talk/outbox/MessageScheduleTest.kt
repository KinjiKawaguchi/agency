package agency.android.app.talk.outbox

import agency.android.client.talk.MessageSendResult
import java.time.Instant
import kotlin.random.Random
import org.junit.Assert.*
import org.junit.Test

class MessageScheduleTest {
    @Test fun `retry intervals never shorten backoff and retain exact material across generated hints`() {
        val entry = MessageStoreFixture().entry()
        val now = Instant.parse("2026-12-04T00:00:00Z").toEpochMilli()
        val random = Random(1857)
        val hints = listOf(null, -1L, 0L, 1L, 3600L, Long.MAX_VALUE) + List(80) { random.nextLong(-500, 10_000) }
        for (attempts in listOf(0, 1, 2, 3, 4, 100, Int.MAX_VALUE)) for (hint in hints) {
            val before = entry.copy(attempts = attempts)
            val after = checkNotNull(before.after(MessageSendResult.Retryable(hint), now))
            val minimum = listOf(5_000L, 15_000L, 60_000L, 300_000L)[attempts.coerceAtMost(3)]
            assertEquals(now + maxOf(minimum, (hint ?: 0L).coerceIn(0, 3600) * 1000), after.nextAtEpochMillis)
            assertEquals(entry.document, after.document)
            assertEquals(entry.publicKey, after.publicKey)
            assertEquals(entry.agentLabel, after.agentLabel)
            assertTrue(after.attempts >= attempts)
            assertNull(after.status)
        }
    }

    @Test fun `exact hour is stopped while one millisecond before remains queued`() {
        val entry = MessageStoreFixture().entry().copy(attempts = 4, status = 503)
        val end = Instant.parse("2026-12-04T01:00:00Z").toEpochMilli()
        val before = checkNotNull(entry.after(MessageSendResult.Retryable(), end - 1))
        val at = checkNotNull(entry.after(MessageSendResult.Retryable(), end))
        assertEquals(MessagePhase.QUEUED, before.phase)
        assertEquals(MessagePhase.STOPPED, at.phase)
        assertNull(at.nextAtEpochMillis); assertNull(at.status)
        assertEquals(entry.document, at.document)
    }
}
