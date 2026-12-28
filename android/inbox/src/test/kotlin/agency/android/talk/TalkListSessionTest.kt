package agency.android.talk

import agency.android.client.node.*
import agency.android.client.reading.Reading
import agency.android.client.talk.*
import kotlinx.coroutines.*
import org.junit.Assert.*
import org.junit.Test
import kotlin.coroutines.*

class TalkListSessionTest {
    private data class Pending(val query: String, val result: Continuation<ConversationList>)
    private class Source(private val retainCancelled: Boolean = false) {
        val pending = ArrayDeque<Pending>()
        suspend fun read(query: String): ConversationList = if (retainCancelled)
            suspendCoroutine { pending.add(Pending(query, it)) }
            else suspendCancellableCoroutine { pending.add(Pending(query, it)) }
        fun answer(value: ConversationList): String = pending.removeFirst().let { it.result.resume(value); it.query }
        fun fail(failure: Exception) = pending.removeFirst().result.resumeWithException(failure)
    }
    private val alice = TalkableAgent("acme", "app", "App", "alice", "Alice", false, unread = 3)
    private val base = ConversationList(listOf(alice), emptyList())
    private val empty = ConversationList(emptyList(), emptyList())
    private fun session(source: Source, scope: CoroutineScope, state: TalkListState = TalkListState(canSearch = true)) =
        TalkListSession(state, scope, source::read, debounceMillis = 0)

    @Test fun `read marks replace only the named node count in list and search`() = runBlocking {
        val source = Source(); val session = session(source, this, TalkListState(canSearch = true, canReadMarks = true))
        val other = alice.copy(team = "site", unread = 6)
        yield(); source.answer(base.copy(agents = listOf(alice, other))); yield()
        session.changeQuery("reply"); yield(); source.answer(base); yield()
        session.marked(alice.key, 9)
        assertEquals(listOf(9L, 6L), session.state.value.base.rows!!.agents.map { it.unread })
        assertEquals(9L, session.state.value.answer.rows!!.agents.single().unread)
        session.close(); session.marked(alice.key, 0)
        assertEquals(Reading.Loading, session.state.value.base); assertEquals(Reading.Loading, session.state.value.answer)
        val unsupported = session(source, this)
        yield(); source.answer(base); yield(); unsupported.marked(alice.key, 0)
        assertEquals(3L, unsupported.state.value.answer.rows!!.agents.single().unread)
        unsupported.close()
    }

    @Test fun `a read the person asks for is started once, and the failure before it stays said until one succeeds`() = runBlocking {
        val source = Source(); val session = session(source, this)
        yield(); source.answer(base); yield()
        session.readAgain(); session.readAgain(); yield()
        assertEquals(1, source.pending.size)
        assertTrue(session.state.value.isReadAsked)
        assertEquals(base, session.state.value.answer.rows)
        source.fail(NodeFailure(Failure.TRANSPORT)); yield()
        assertFalse(session.state.value.isReadAsked)
        assertEquals(TalkProblem.UNREACHABLE, session.state.value.problem)
        assertEquals(base, session.state.value.answer.rows)
        session.readAgain(); yield()
        assertEquals(TalkProblem.UNREACHABLE, session.state.value.problem)
        source.answer(base); yield()
        assertNull(session.state.value.problem)
        assertFalse(session.state.value.isReadAsked)
        session.close()
    }

    @Test fun `asking while a read is under way waits for that one`() = runBlocking {
        val source = Source(); val session = session(source, this)
        yield()
        session.readAgain(); yield()
        assertEquals(1, source.pending.size)
        assertTrue(session.state.value.isReadAsked)
        source.answer(base); yield()
        assertFalse(session.state.value.isReadAsked)
        session.close()
    }

    @Test fun `initial read has no stand-in answer and unavailable clients send nothing`() = runBlocking {
        val source = Source()
        val session = session(source, this)
        assertEquals(Reading.Loading, session.state.value.answer)
        assertNotNull(session.state.value.asking)
        yield()
        assertEquals("", source.answer(base)); yield()
        assertEquals(Reading.Complete(base), session.state.value.answer)
        for (access in listOf(TalkAccess.HIDDEN, TalkAccess.UNAVAILABLE)) {
            val unavailable = session(source, this, TalkListState(access = access))
            unavailable.refresh(); unavailable.changeQuery("hello"); yield()
            assertTrue(source.pending.isEmpty())
            assertEquals(Reading.Loading, unavailable.state.value.answer)
            unavailable.close()
        }
        session.close()
    }

    @Test fun `a list missing a team is partial and a failed first read is unreadable, never an empty whole`() = runBlocking {
        val source = Source(); val session = session(source, this)
        yield(); source.fail(NodeFailure(Failure.TRANSPORT)); yield()
        assertTrue(session.state.value.answer is Reading.Unreadable)
        assertNull(session.state.value.answer.rows)
        session.refresh(); yield()
        assertEquals("no stand-in while it is asked again", Reading.Loading, session.state.value.answer)
        val missing = UnreadTeam("acme", "site")
        source.answer(base.copy(unavailable = listOf(missing))); yield()
        val partial = session.state.value.answer as Reading.Partial
        assertEquals(listOf(missing), partial.missing.map { it.part })
        assertTrue(session.state.value.base is Reading.Partial)
        assertEquals(base.agents, session.state.value.answer.rows!!.agents)
        session.close()
    }

    @Test fun `search failure keeps the last answer and retry sends the same query`() = runBlocking {
        val source = Source(); val session = session(source, this)
        yield(); source.answer(base); yield()
        session.changeQuery("  words 😀  "); yield()
        assertNotNull(session.state.value.asking)
        assertEquals(Reading.Complete(base), session.state.value.answer)
        source.fail(NodeFailure(Failure.TRANSPORT)); yield()
        assertEquals(Reading.Complete(base), session.state.value.answer)
        assertEquals(TalkProblem.UNREACHABLE, session.state.value.problem)
        session.refresh(); yield()
        assertEquals("  words 😀  ", source.answer(empty)); yield()
        assertEquals(Reading.Complete(empty), session.state.value.answer)
        assertEquals(Reading.Complete(base), session.state.value.base)
        assertNull(session.state.value.problem)
        assertNull(session.state.value.asking)
        session.close()
    }

    @Test fun `clearing search restores the unfiltered list before its next answer`() = runBlocking {
        val source = Source(); val session = session(source, this)
        yield(); source.answer(base); yield()
        session.changeQuery("none"); yield(); source.answer(empty); yield()
        session.changeQuery("\u0085"); yield()
        assertEquals(Reading.Complete(base), session.state.value.answer)
        assertEquals("", source.answer(base)); yield()
        assertEquals(Reading.Complete(base), session.state.value.base)
        session.close()
    }

    @Test fun `an older success or failure cannot replace the latest search`() = runBlocking {
        for (failed in listOf(false, true)) {
            val source = Source(retainCancelled = true); val session = session(source, this)
            yield(); source.answer(base); yield()
            session.changeQuery("old"); yield()
            val old = source.pending.removeFirst()
            session.changeQuery("new"); yield(); source.answer(empty); yield()
            if (failed) old.result.resumeWithException(ConversationHttpFailure(403)) else old.result.resume(base)
            yield()
            assertEquals(Reading.Complete(empty), session.state.value.answer)
            assertEquals(TalkAccess.AVAILABLE, session.state.value.access)
            assertNull(session.state.value.problem)
            session.close()
        }
    }

    @Test fun `close discards an answer still in flight`() = runBlocking {
        val source = Source(retainCancelled = true); val session = session(source, this)
        yield(); session.close(); source.answer(base); yield()
        session.refresh(); session.changeQuery("new"); yield()
        val requestsAfterClose = source.pending.size
        while (source.pending.isNotEmpty()) source.answer(empty)
        yield()
        assertEquals(TalkAccess.HIDDEN, session.state.value.access)
        assertEquals(Reading.Loading, session.state.value.answer)
        assertEquals(Reading.Loading, session.state.value.base)
        assertEquals(0, requestsAfterClose)
    }

    @Test fun `403 clears private rows and prevents further requests`() = runBlocking {
        val source = Source(); val session = session(source, this)
        yield(); source.answer(base); yield()
        session.refresh(); yield(); source.fail(ConversationHttpFailure(403)); yield()
        session.refresh(); session.changeQuery("find"); yield()
        assertEquals(TalkAccess.HIDDEN, session.state.value.access)
        assertEquals(Reading.Loading, session.state.value.answer)
        assertNull(session.state.value.problem)
        assertTrue(source.pending.isEmpty())
    }

    @Test fun `failure kinds are reader words and never keep an exception body`() = runBlocking {
        val cases = listOf(
            NodeFailure(Failure.TRANSPORT) to TalkProblem.UNREACHABLE,
            ConversationHttpFailure(400) to TalkProblem.REFUSED,
            ConversationHttpFailure(404) to TalkProblem.REFUSED,
            ConversationHttpFailure(499) to TalkProblem.REFUSED,
            ConversationHttpFailure(500) to TalkProblem.OTHER,
            ConversationHttpFailure(302) to TalkProblem.OTHER,
            NodeFailure(Failure.INVALID_RESPONSE) to TalkProblem.OTHER,
            IllegalStateException("private diagnostic") to TalkProblem.OTHER,
        )
        for ((failure, problem) in cases) {
            val source = Source(); val session = session(source, this)
            yield(); source.fail(failure); yield()
            assertEquals(problem, session.state.value.problem)
            assertFalse(session.state.value.toString().contains("private diagnostic"))
            assertNull(session.state.value.asking)
            session.close()
        }
    }

    @Test fun `search requires its capability and one hundred scalar input at most`() = runBlocking {
        for (enabled in listOf(false, true)) {
            val source = Source(); val session = session(source, this, TalkListState(canSearch = enabled))
            session.changeQuery("before first answer"); yield()
            source.answer(base); yield()
            session.changeQuery("😀".repeat(101)); session.changeQuery("\uD800"); yield()
            assertEquals("", session.state.value.query)
            assertTrue(source.pending.isEmpty())
            session.changeQuery("😀".repeat(100)); yield()
            if (enabled) { assertEquals("😀".repeat(100), source.answer(empty)); yield() }
            else assertTrue(source.pending.isEmpty())
            session.close()
        }
    }
}
