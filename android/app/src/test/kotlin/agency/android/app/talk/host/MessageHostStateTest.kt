package agency.android.app.talk.host

import agency.android.app.enrollment.KeyScope
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.*
import agency.android.client.reading.Reading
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
class MessageHostStateTest {
    @get:Rule val temporary = TemporaryFolder()
    private val f = MessageStoreFixture()
    private val key = ConversationKey("acme", "app", "worker-7")
    private val messages get() = FileMessageStore(File(temporary.root, "messages"), syncDirectory = {})
    private val drafts get() = FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {})
    private var failRead = false
    private var failDraft = false
    private var posts = 0
    private val storage by lazy { HostTalkStorage(object : MessageStore by messages {
        override fun read(scope: KeyScope): MessageSnapshot {
            if (failRead) throw MessageStoreUnavailable()
            return messages.read(scope)
        }
    }, object : MessageDraftStore by drafts {
        override fun write(previous: DraftSnapshot, text: String): DraftSnapshot? {
            if (failDraft) throw DraftUnavailable()
            return drafts.write(previous, text)
        }
    }, FileTalkRetirements(File(temporary.root, "retired"), syncDirectory = {})) }
    private val port = object : MessageHostPort {
        override suspend fun refresh() = mapOf("acme" to MessageReadiness.READY)
        override suspend fun sign(submission: MessageSubmission) = f.entry(text = submission.text)
        override suspend fun authorized(message: KeptMessage) = true
        override suspend fun send(message: KeptMessage): MessageSendResult { posts++; return MessageSendResult.Retryable() }
    }
    private fun host(jobs: CoroutineScope, io: CoroutineDispatcher) = HostMessages(f.scope, jobs, storage, port,
        Clock.fixed(Instant.parse("2026-12-04T00:00:01Z"), ZoneOffset.UTC), io, { true }, {})

    @Test fun unreadableQueueKeepsDraftEditsAndReadAgainDoesNotClearStoredDocuments() = runTest {
        messages.write(messages.read(f.scope), listOf(f.entry(phase = MessagePhase.UNEXPECTED)))
        val original = messages.read(f.scope).entries.single().document
        failRead = true
        val host = host(backgroundScope, StandardTestDispatcher(testScheduler)); runCurrent()
        val editor = host.editor(key, "Worker"); runCurrent(); editor.edit("new text"); runCurrent()
        assertFalse(editor.state.value.composition.canSubmit)
        assertEquals("new text", drafts.read(DraftScope(f.scope, key)).text)
        host.refresh(); runCurrent(); assertTrue(host.state.value is Reading.Unreadable)
        failRead = false; host.refresh(); runCurrent()
        assertTrue(editor.state.value.composition.canSubmit)
        assertEquals(original, messages.read(f.scope).entries.single().document)
        assertEquals(0, posts); host.close().join()
    }

    @Test fun failedQueueReadDuringDeliveryStopsAndKeepsTheOriginalDocument() = runTest {
        val host = host(backgroundScope, StandardTestDispatcher(testScheduler)); runCurrent()
        val editor = host.editor(key, "Worker"); runCurrent(); editor.edit("message"); runCurrent()
        host.submit(key); runCurrent(); val original = messages.read(f.scope).entries.single().document
        failRead = true; host.refresh(); runCurrent()
        assertTrue(host.state.value is Reading.Unreadable)
        assertFalse(editor.state.value.composition.canSubmit)
        assertEquals(original, messages.read(f.scope).entries.single().document)
        advanceTimeBy(60_000); runCurrent(); assertEquals(1, posts)
        host.close().join()
    }

    @Test fun anOpenInspectionSerializesRetentionAndItsPost() = runTest {
        val io = StandardTestDispatcher(testScheduler)
        val host = host(backgroundScope, io); runCurrent()
        val editor = host.editor(key, "Worker"); runCurrent(); editor.edit("message"); runCurrent()
        val release = CompletableDeferred<Unit>()
        val inspection = backgroundScope.launch { storage.inspect(f.scope.origin, io) { release.await() } }
        runCurrent(); host.submit(key); runCurrent()
        assertEquals(0, posts); assertTrue(messages.read(f.scope).entries.isEmpty())
        release.complete(Unit); inspection.join(); runCurrent()
        assertEquals(1, posts); assertEquals(1, messages.read(f.scope).entries.size)
        host.close().join()
    }

    @Test fun closedEditorsRejectLateScreenEdits() = runTest {
        val host = host(backgroundScope, StandardTestDispatcher(testScheduler)); runCurrent()
        val editor = host.editor(key, "Worker"); runCurrent(); editor.edit("last edit"); runCurrent()
        host.close().join(); editor.edit("late edit")
        assertEquals("last edit", editor.state.value.composition.draft)
    }

    @Test fun anUnsavedEditIsUnknownAndAnotherEditInvalidatesTheConfirmationRevision() = runTest {
        val host = host(backgroundScope, StandardTestDispatcher(testScheduler)); runCurrent()
        val editor = host.editor(key, "Worker"); runCurrent(); failDraft = true
        editor.edit("first"); runCurrent()
        val first = host.inspected(TalkHomeSnapshot.empty())
        assertNull(first.drafts)
        editor.edit("second"); runCurrent()
        val second = host.inspected(TalkHomeSnapshot.empty())
        assertNull(second.drafts); assertNotEquals(first.revision, second.revision)
        failDraft = false; editor.edit("third"); runCurrent()
        val saved = host.inspected(TalkHomeSnapshot(HomeContents(emptySet(), ""), drafts.inspectHome(f.scope.origin)))
        assertEquals(1, saved.drafts?.ids?.size)
        host.close().join()
    }
}
