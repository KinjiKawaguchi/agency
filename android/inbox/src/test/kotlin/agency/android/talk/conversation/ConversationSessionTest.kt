package agency.android.talk.conversation

import agency.android.client.reading.Reading
import agency.android.client.talk.*
import agency.android.talk.TalkAccess
import kotlinx.coroutines.*
import org.junit.Assert.*
import org.junit.Test
import kotlin.coroutines.*

class ConversationSessionTest {
    private val key = ConversationKey("acme", "app", "alice")
    private val entries = (1..3).map { ConversationEntry("reply-$it", "2026-01-01T00:00:00Z", "reply", "Reply $it", inReplyTo = emptyList()) }
    private val answer = Conversation("acme", "app", "App", "alice", "Alice", false, entries, readAt = "2026-01-01T00:00:00Z")
    private class Source(val late: Boolean = false) {
        val reads = ArrayDeque<Continuation<Conversation>>()
        val marks = ArrayDeque<Pair<String, Continuation<ReadMarked>>>()
        var counts = emptyList<Long>()
        var denied = 0
        suspend fun read(): Conversation = if (late) suspendCoroutine { reads.add(it) }
            else suspendCancellableCoroutine { reads.add(it) }
        suspend fun mark(id: String): ReadMarked = if (late) suspendCoroutine { marks.add(id to it) }
            else suspendCancellableCoroutine { marks.add(id to it) }
    }
    private fun Source.session(scope: CoroutineScope, canMark: Boolean = true, access: TalkAccess = TalkAccess.AVAILABLE, marks: ReadMarkGate = ReadMarkGate()) =
        ConversationSession(key, ConversationState(access = access), canMark, scope, ::read, ::mark,
            { counts = counts + it }, { denied++ }, marks)

    @Test fun `the client's read and mark run on the context the session is given`() = runBlocking {
        val threads = java.util.concurrent.CopyOnWriteArrayList<Thread>()
        val client = object : Conversations {
            override val account = "alice"; override val isGuest = false; override val available = true
            override val canSearch = false; override val canMarkRead = true
            override fun list() = error("not read here")
            override fun search(query: String) = error("not read here")
            override fun conversation(key: ConversationKey) = answer.also { threads += Thread.currentThread() }
            override fun markRead(key: ConversationKey, through: String) = ReadMarked(0).also { threads += Thread.currentThread() }
            override fun send(submission: SignedMessageSubmission) = error("not sent here")
        }
        val session = ConversationSession(client, key, this, {}, {}, reads = EmptyCoroutineContext)
        withTimeout(5_000) { while (session.state.value.conversation == null) yield() }
        session.visible(setOf("reply-3"))
        withTimeout(5_000) { while (threads.size < 2) yield() }
        session.close()
        assertEquals(listOf(Thread.currentThread()), threads.distinct())
    }

    @Test fun `fetching never marks and only known visible entries can mark`() = runBlocking {
        val source = Source(); val session = source.session(this)
        session.visible(setOf("reply-3")); yield()
        assertTrue(source.marks.isEmpty())
        source.reads.removeFirst().resume(answer); yield()
        assertNull(session.state.value.unread)
        assertTrue(source.marks.isEmpty())
        session.visible(setOf("not-in-this-conversation")); yield()
        assertTrue(source.marks.isEmpty())
        session.visible(setOf("reply-1", "reply-2")); yield()
        val (id, result) = source.marks.removeFirst()
        assertEquals("reply-2", id)
        result.resume(ReadMarked(7)); yield()
        assertEquals(7L, session.state.value.unread)
        assertEquals(listOf(7L), source.counts)
        session.visible(setOf("reply-1")); session.visible(setOf("reply-2")); yield()
        assertTrue(source.marks.isEmpty())
        session.close()
    }

    @Test fun `marks are serialized and use the newest actually visible entry`() = runBlocking {
        val source = Source(); val session = source.session(this)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-1")); yield()
        session.visible(setOf("reply-3")); yield()
        assertEquals(1, source.marks.size)
        source.marks.removeFirst().second.resume(ReadMarked(2)); yield(); yield()
        val (id, result) = source.marks.removeFirst()
        assertEquals("reply-3", id)
        result.resume(ReadMarked(0)); yield()
        assertEquals(listOf(2L, 0L), source.counts)
        session.close()
    }

    @Test fun `a pending newer mark waits when its entries are no longer visible`() = runBlocking {
        val source = Source(); val session = source.session(this)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-1")); yield()
        session.visible(setOf("reply-3")); session.visible(emptySet())
        source.marks.removeFirst().second.resume(ReadMarked(2)); yield(); yield()
        assertTrue(source.marks.isEmpty())
        session.visible(setOf("reply-3")); yield()
        assertEquals("reply-3", source.marks.removeFirst().first)
        session.close()
    }

    @Test fun `a node not read yet and a missing capability never mark`() = runBlocking {
        for (capability in listOf(false, true)) {
            val source = Source(); val session = source.session(this, capability)
            yield(); source.reads.removeFirst().resume(if (capability) answer.copy(readAt = null) else answer); yield()
            session.visible(setOf("reply-3")); yield()
            assertTrue(source.marks.isEmpty())
            session.close()
        }
        for (access in listOf(TalkAccess.HIDDEN, TalkAccess.UNAVAILABLE)) {
            val source = Source(); val session = source.session(this, access = access)
            session.refresh(); session.visible(setOf("reply-1")); yield()
            assertTrue(source.reads.isEmpty()); assertTrue(source.marks.isEmpty())
            session.close()
        }
    }

    @Test fun `403 while reading clears the conversation and denies access`() = runBlocking {
        val source = Source(); val session = source.session(this)
        yield(); source.reads.removeFirst().resumeWithException(ConversationHttpFailure(403)); yield()
        assertEquals(TalkAccess.HIDDEN, session.state.value.access)
        assertNull(session.state.value.conversation); assertEquals(1, source.denied)
        session.refresh(); session.visible(setOf("reply-3")); yield()
        assertTrue(source.reads.isEmpty()); assertTrue(source.marks.isEmpty())
    }

    @Test fun `403 while marking keeps the conversation but stops marks across openings`() = runBlocking {
        val source = Source(); val gate = ReadMarkGate(); var session = source.session(this, marks = gate)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-1")); yield()
        source.marks.removeFirst().second.resumeWithException(ConversationHttpFailure(403)); yield()
        assertEquals(answer, session.state.value.conversation)
        assertNull(session.state.value.problem); assertEquals(0, source.denied)
        session.visible(setOf("reply-3")); yield(); assertTrue(source.marks.isEmpty())
        session.close(); session = source.session(this, marks = gate)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-3")); yield(); assertTrue(source.marks.isEmpty())
        assertEquals(answer, session.state.value.conversation)
        session.close()
    }

    @Test fun `a failed mark never invents a count or retries on every layout`() = runBlocking {
        val source = Source(); val session = source.session(this)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-2")); yield()
        source.marks.removeFirst().second.resumeWithException(IllegalStateException("private diagnostic")); yield()
        assertNull(session.state.value.unread); assertTrue(source.counts.isEmpty())
        assertEquals(answer, session.state.value.conversation)
        assertNull(session.state.value.problem)
        assertFalse(session.state.value.toString().contains("private diagnostic"))
        repeat(3) { session.visible(setOf("reply-2")); yield() }
        assertTrue(source.marks.isEmpty())
        session.refresh(); yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-2")); yield()
        val (id, retry) = source.marks.removeFirst()
        assertEquals("reply-2", id)
        retry.resumeWithException(ConversationHttpFailure(500)); yield()
        session.refresh(); yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-2")); yield()
        assertTrue(source.marks.isEmpty())
        session.close()
    }

    @Test fun `404 and transport failures keep the last node count without a notice`() = runBlocking {
        for (error in listOf(ConversationHttpFailure(404), ConversationHttpFailure(500))) {
            val source = Source(); val session = source.session(this)
            yield(); source.reads.removeFirst().resume(answer); yield()
            session.visible(setOf("reply-1")); yield()
            source.marks.removeFirst().second.resume(ReadMarked(8)); yield()
            session.visible(setOf("reply-2")); yield()
            source.marks.removeFirst().second.resumeWithException(error); yield()
            assertEquals(8L, session.state.value.unread); assertEquals(listOf(8L), source.counts)
            assertEquals(answer, session.state.value.conversation); assertNull(session.state.value.problem)
            session.close()
        }
    }

    @Test fun `reopening permits one retry but fetching and unseen rows never trigger it`() = runBlocking {
        val source = Source(); val gate = ReadMarkGate(); var session = source.session(this, marks = gate)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-3")); yield()
        source.marks.removeFirst().second.resumeWithException(ConversationHttpFailure(500)); yield()
        session.close(); session = source.session(this, marks = gate)
        yield(); source.reads.removeFirst().resume(answer); yield()
        assertTrue(source.marks.isEmpty())
        session.visible(emptySet()); yield(); assertTrue(source.marks.isEmpty())
        session.visible(setOf("reply-3")); yield()
        source.marks.removeFirst().second.resumeWithException(ConversationHttpFailure(500)); yield()
        session.close(); session = source.session(this, marks = gate)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.visible(setOf("reply-3")); yield(); assertTrue(source.marks.isEmpty())
        session.close()
    }

    @Test fun `refresh retains the last read on failure but 404 clears it`() = runBlocking {
        val source = Source(); val session = source.session(this)
        yield(); source.reads.removeFirst().resume(answer); yield()
        session.refresh(); yield(); source.reads.removeFirst().resumeWithException(ConversationHttpFailure(500)); yield()
        assertEquals(answer, session.state.value.conversation)
        assertEquals(ConversationProblem.READ, session.state.value.problem)
        session.refresh(); yield(); source.reads.removeFirst().resumeWithException(ConversationHttpFailure(404)); yield()
        assertNull(session.state.value.conversation)
        assertEquals(ConversationProblem.NOT_FOUND, session.state.value.problem)
        session.visible(setOf("reply-3")); yield(); assertTrue(source.marks.isEmpty())
        session.close()
    }

    @Test fun `a conversation never read whole is loading or unreadable, never an empty thread`() = runBlocking {
        val source = Source(); val session = source.session(this)
        yield()
        assertEquals(Reading.Loading, session.state.value.read); assertTrue(session.state.value.asking)
        source.reads.removeFirst().resumeWithException(IllegalStateException("private diagnostic")); yield()
        assertTrue(session.state.value.read is Reading.Unreadable); assertNull(session.state.value.conversation)
        assertFalse(session.state.value.toString().contains("private diagnostic"))
        session.refresh(); yield()
        assertTrue("the failure stays until an answer comes", session.state.value.read is Reading.Unreadable)
        source.reads.removeFirst().resume(answer); yield()
        assertEquals(Reading.Complete(answer), session.state.value.read)
        session.refresh(); yield(); source.reads.removeFirst().resumeWithException(ConversationHttpFailure(404)); yield()
        assertTrue("a conversation the node no longer has is not kept", session.state.value.read is Reading.Unreadable)
        session.close()
    }

    @Test fun `late reads and mark replies cannot restore a closed conversation`() = runBlocking {
        for (marking in listOf(false, true)) {
            val source = Source(late = true); val session = source.session(this)
            yield()
            if (marking) {
                source.reads.removeFirst().resume(answer); yield()
                session.visible(setOf("reply-3")); yield()
                session.close(); source.marks.removeFirst().second.resume(ReadMarked(0))
            } else { session.close(); source.reads.removeFirst().resume(answer) }
            yield()
            assertEquals(TalkAccess.HIDDEN, session.state.value.access)
            assertNull(session.state.value.conversation); assertNull(session.state.value.unread)
            assertTrue(source.counts.isEmpty())
        }
    }

    @Test fun `a stale refresh failure cannot deny a newer successful read`() = runBlocking {
        val source = Source(late = true); val session = source.session(this)
        yield(); val old = source.reads.removeFirst()
        session.refresh(); yield(); source.reads.removeFirst().resume(answer); yield()
        old.resumeWithException(ConversationHttpFailure(403)); yield()
        assertEquals(answer, session.state.value.conversation)
        assertEquals(0, source.denied); assertEquals(TalkAccess.AVAILABLE, session.state.value.access)
        session.close()
    }
}
