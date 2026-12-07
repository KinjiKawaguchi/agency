package agency.android.app.talk.host

import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.*
import agency.android.client.talk.*
import agency.android.talk.composer.*
import java.io.File
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class MessageHostCriteriaTest {
    @get:Rule val temporary = TemporaryFolder()
    private val dispatcher = StandardTestDispatcher()
    private val f = MessageStoreFixture()
    private val key = ConversationKey("acme", "app", "worker-7")
    private val clock = object : Clock() {
        override fun getZone() = ZoneOffset.UTC
        override fun withZone(zone: java.time.ZoneId) = this
        override fun instant() = Instant.parse("2026-12-04T00:00:01Z").plusMillis(dispatcher.scheduler.currentTime)
    }
    private val messages get() = FileMessageStore(File(temporary.root, "messages"), syncDirectory = {})
    private val drafts get() = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})
    private var active = true
    private var posts = 0
    private var signs = 0
    private var result: MessageSendResult = MessageSendResult.Accepted
    private var prompt: CompletableDeferred<Unit>? = null
    private var failDraft = false
    private var failKeep = false
    private val port = object : MessageHostPort {
        override suspend fun refresh() = mapOf("acme" to MessageReadiness.READY)
        override suspend fun sign(submission: MessageSubmission): KeptMessage {
            signs++; prompt?.await()
            return f.entry(id = "%032x".format(signs), text = submission.text)
        }
        override suspend fun authorized(message: KeptMessage) = true
        override suspend fun send(message: KeptMessage): MessageSendResult {
            assertTrue(messages.read(f.scope).entries.contains(message))
            posts++; return result
        }
    }

    @Test fun retainsBeforePostAndClearsOnlyTheSubmittedRevision() = runTest(dispatcher) {
        val host = host(backgroundScope); runCurrent()
        val draft = editor(host); runCurrent(); draft.edit("first"); runCurrent()
        prompt = CompletableDeferred(); invoke(host, "submit", key); runCurrent()
        draft.edit("later"); runCurrent(); prompt!!.complete(Unit); runCurrent()
        assertEquals(1, signs); assertEquals(1, posts)
        assertEquals("later", draft.state.value.composition.draft)
        assertEquals("later", drafts.read(DraftScope(f.scope, key)).text)
        assertTrue(messages.read(f.scope).entries.isEmpty())
        stop(host)
    }

    @Test fun draftFailureDoesNotBlockSigningButRetentionFailureBlocksPost() = runTest(dispatcher) {
        val host = host(backgroundScope); runCurrent()
        val draft = editor(host); runCurrent(); failDraft = true
        draft.edit("message"); runCurrent(); assertTrue(draft.state.value.saveFailed)
        failKeep = true; invoke(host, "submit", key); runCurrent()
        assertEquals(1, signs); assertEquals(0, posts)
        assertEquals("message", draft.state.value.composition.draft)
        assertEquals(MessageProblem.KEEPING, draft.state.value.composition.problem)
        stop(host)
    }

    @Test fun closingCancelsPromptAndJoinsEveryWriterBeforeRetirement() = runTest(dispatcher) {
        val host = host(backgroundScope); runCurrent()
        val draft = editor(host); runCurrent(); draft.edit("message"); runCurrent()
        prompt = CompletableDeferred(); invoke(host, "submit", key); runCurrent()
        val stopped = invoke(host, "close") as Job
        stopped.join(); active = false
        messages.removeHome(f.scope.origin); drafts.removeHome(f.scope.origin)
        prompt!!.complete(Unit); runCurrent(); draft.edit("late"); runCurrent()
        assertEquals(0, posts); assertTrue(messages.read(f.scope).entries.isEmpty())
        assertEquals("", drafts.read(DraftScope(f.scope, key)).text)
    }

    @Test fun retriesKeptBytesWithoutSigningAgainAndPausesForSignIn() = runTest(dispatcher) {
        val host = host(backgroundScope); runCurrent()
        val draft = editor(host); runCurrent(); draft.edit("message"); runCurrent()
        result = MessageSendResult.Retryable(); invoke(host, "submit", key); runCurrent()
        assertEquals(1, posts); val original = messages.read(f.scope).entries.single().document
        result = MessageSendResult.SignInRequired; advanceTimeBy(5_000); runCurrent()
        assertEquals(2, posts)
        assertEquals(MessagePhase.SIGN_IN, messages.read(f.scope).entries.single().phase)
        advanceTimeBy(60_000); runCurrent(); assertEquals(2, posts)
        result = MessageSendResult.Accepted; invoke(host, "refresh"); runCurrent()
        assertEquals(3, posts); assertEquals(1, signs)
        assertTrue(original.contains("message")); assertTrue(messages.read(f.scope).entries.isEmpty())
        stop(host)
    }

    @Test fun unreadableOutboxNeverStartsASenderOrPretendsTheQueueIsEmpty() = runTest(dispatcher) {
        messages.write(messages.read(f.scope), listOf(f.entry()))
        File(temporary.root, "messages").listFiles()!!.single { it.extension == "json" }.writeText("broken")
        val host = host(backgroundScope); runCurrent()
        val state = (invoke(host, "getState") as kotlinx.coroutines.flow.StateFlow<*>).value!!
        assertEquals("Unreadable", state.javaClass.simpleName)
        val draft = editor(host); runCurrent(); draft.edit("message"); invoke(host, "submit", key); runCurrent()
        assertEquals(0, signs); assertEquals(0, posts)
        stop(host)
    }

    @Test fun unexpectedNeverResendsOnRefreshAndOnlyAnObservedCopySettlesIt() = runTest(dispatcher) {
        val host = host(backgroundScope); runCurrent()
        val draft = editor(host); runCurrent(); draft.edit("message"); runCurrent()
        result = MessageSendResult.Unexpected(502); invoke(host, "submit", key); runCurrent()
        val kept = messages.read(f.scope).entries.single()
        assertEquals(MessagePhase.UNEXPECTED, kept.phase)
        invoke(host, "refresh"); runCurrent(); advanceTimeBy(60_000); runCurrent()
        assertEquals(1, posts); assertEquals(kept.document, messages.read(f.scope).entries.single().document)
        val empty = Conversation("acme", "app", "App", "worker-7", "Worker", false, emptyList())
        invoke(host, "observed", empty); runCurrent()
        assertEquals(1, messages.read(f.scope).entries.size)
        val found = empty.copy(entries = listOf(ConversationEntry("%032x".format(1),
            "2026-12-04T00:00:00Z", "message", "message")))
        invoke(host, "observed", found); runCurrent()
        assertTrue(messages.read(f.scope).entries.isEmpty()); assertEquals(1, posts)
        stop(host)
    }

    @Test fun unexpectedSendAgainReturnsTextAsANewMessageAndDiscardRemovesIt() = runTest(dispatcher) {
        val host = host(backgroundScope); runCurrent()
        val draft = editor(host); runCurrent(); draft.edit("message"); runCurrent()
        result = MessageSendResult.Unexpected(); invoke(host, "submit", key); runCurrent()
        val original = messages.read(f.scope).entries.single().document
        invoke(host, "writeAgain", original); runCurrent()
        assertEquals("message", draft.state.value.composition.draft)
        assertTrue(messages.read(f.scope).entries.isEmpty()); assertEquals(1, posts)
        invoke(host, "submit", key); runCurrent()
        val next = messages.read(f.scope).entries.single().document
        assertNotEquals(original, next); assertEquals(2, signs)
        invoke(host, "discard", next); runCurrent()
        assertTrue(messages.read(f.scope).entries.isEmpty()); assertEquals(2, posts)
        stop(host)
    }

    private fun editor(host: Any) = invoke(host, "editor", key, "Worker") as MessageDraftSession
    private suspend fun stop(host: Any) { (invoke(host, "close") as Job).join() }
    private fun host(jobs: CoroutineScope): Any {
        val store = object : MessageStore by messages {
            override fun write(previous: MessageSnapshot, entries: List<KeptMessage>): MessageSnapshot? {
                if (failKeep) throw MessageStoreUnavailable()
                return messages.write(previous, entries)
            }
        }
        val draftStore = object : MessageDraftStore by drafts {
            override fun write(previous: DraftSnapshot, text: String): DraftSnapshot? {
                if (failDraft) throw DraftUnavailable()
                return drafts.write(previous, text)
            }
        }
        val storage = HostTalkStorage(store, draftStore,
            FileTalkRetirements(File(temporary.root, "retirements"), syncDirectory = {}))
        return Class.forName("agency.android.app.talk.host.HostMessages").declaredConstructors
            .single { !it.isSynthetic }.newInstance(f.scope, jobs, storage, port, clock, dispatcher, { active }, {})
    }
    private fun invoke(target: Any, name: String, vararg args: Any?): Any? = target.javaClass.methods
        .single { it.name == name && it.parameterCount == args.size }.invoke(target, *args)
}
