package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.ConversationKey
import agency.android.talk.composer.*
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test
import kotlin.random.Random

@org.junit.Ignore("#1857")
@OptIn(ExperimentalCoroutinesApi::class)
class MessageDraftSessionTest {
    private val key = ConversationKey("acme", "app", "builder")
    private val scope = DraftScope(KeyScope("https://example.test", "alice"), key)
    private val initial = MessageComposition(MessageScope(scope.owner.origin, scope.owner.account, key),
        "Builder", MessageReadiness.READY)

    @Test fun restoresOnlyUntouchedInputWithoutWritingItAgain() = runTest {
        val disk = Disk("kept draft")
        val editor = MessageDraftSession(initial, backgroundScope, disk)
        runCurrent()
        assertEquals("kept draft", editor.state.value.composition.draft)
        assertTrue(editor.state.value.composition.canSubmit)
        assertEquals(emptyList<String>(), disk.writes)
        assertFalse(editor.state.value.unreadable)
    }

    @Test fun typingBeforeTheReadCompletesWinsAndIsSaved() = runTest {
        val gate = CompletableDeferred<Unit>()
        val disk = Disk("old").apply { beforeRead = { gate.await() } }
        val editor = MessageDraftSession(initial, backgroundScope, disk)
        runCurrent(); editor.edit("new"); gate.complete(Unit); runCurrent()
        assertEquals("new", editor.state.value.composition.draft)
        assertEquals("new", disk.text)
        assertEquals(listOf("new"), disk.writes)
    }

    @Test fun unreadableValueIsPreservedUntilEditingAndTheFirstGoodWriteClearsTheNotice() = runTest {
        val disk = Disk().apply { unreadable = true }
        val editor = MessageDraftSession(initial, backgroundScope, disk)
        runCurrent()
        assertTrue(editor.state.value.unreadable)
        assertEquals(emptyList<String>(), disk.writes)
        editor.edit("replacement"); assertTrue(editor.state.value.composition.canSubmit)
        runCurrent()
        assertEquals(1, disk.replacements)
        assertEquals("replacement", disk.text)
        assertFalse(editor.state.value.unreadable)
    }

    @Test fun failedReplacementKeepsTextAndSendAndTheNextEditRetries() = runTest {
        val disk = Disk().apply { unreadable = true; failWrite = true }
        val editor = MessageDraftSession(initial, backgroundScope, disk)
        runCurrent(); editor.edit("first"); runCurrent()
        assertTrue(editor.state.value.saveFailed)
        assertTrue(editor.state.value.composition.canSubmit)
        assertEquals("first", editor.state.value.composition.draft)
        assertTrue(disk.unreadable)
        disk.failWrite = false; editor.edit("second"); runCurrent()
        assertFalse(editor.state.value.saveFailed); assertFalse(editor.state.value.unreadable)
        assertEquals("second", disk.text)
    }

    @Test fun absentAndUnknownReadFailuresDoNotClaimAnUnreadableStoredValue() = runTest {
        val absent = MessageDraftSession(initial, backgroundScope, Disk()); runCurrent()
        assertFalse(absent.state.value.unreadable)
        val disk = Disk("stored").apply { failRead = true }
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        assertFalse(editor.state.value.unreadable)
        editor.edit("typed"); runCurrent()
        assertTrue(editor.state.value.saveFailed); assertTrue(editor.state.value.composition.canSubmit)
        disk.failRead = false; editor.edit("typed again"); runCurrent()
        assertEquals("typed again", editor.state.value.composition.draft)
        assertEquals("typed again", disk.text)
        assertFalse(editor.state.value.saveFailed)
    }

    @Test fun writesAreSerialAndAnOlderCompletionNeverReplacesNewInput() = runTest {
        val gate = CompletableDeferred<Unit>()
        val disk = Disk().apply { beforeWrite = { if (it == "first") gate.await() } }
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        editor.edit("first"); runCurrent()
        editor.edit("second"); editor.edit("latest"); runCurrent()
        assertEquals(1, disk.activeWrites)
        assertEquals("latest", editor.state.value.composition.draft)
        gate.complete(Unit); runCurrent()
        assertEquals(listOf("first", "latest"), disk.writes)
        assertEquals("latest", disk.text); assertEquals(1, disk.maxWrites)
    }

    @Test fun anOlderSuccessfulWriteCannotClearTheFailureOfUnsavedNewInput() = runTest {
        val disk = Disk().apply { failWrite = true }
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        editor.edit("failed"); runCurrent(); assertTrue(editor.state.value.saveFailed)
        val gate = CompletableDeferred<Unit>(); val latest = CompletableDeferred<Unit>()
        disk.failWrite = false; disk.beforeWrite = { if (it == "second") gate.await() else latest.await() }
        editor.edit("second"); runCurrent(); editor.edit("third"); gate.complete(Unit); runCurrent()
        assertTrue(editor.state.value.saveFailed)
        latest.complete(Unit); runCurrent(); assertFalse(editor.state.value.saveFailed)
    }

    @Test fun staleTicketsNeverAcquireFreshPermissionToOverwriteOrRestoreRetiredDrafts() = runTest {
        val disk = Disk()
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        disk.generation = "retired"; editor.edit("late"); runCurrent()
        assertTrue(editor.state.value.saveFailed); assertEquals("", disk.text)
        editor.edit("later"); runCurrent()
        assertEquals(1, disk.reads); assertEquals(1, disk.attempts)
        assertEquals("", disk.text); assertTrue(editor.state.value.composition.canSubmit)
    }

    @Test fun keepingASignedMessageClearsOnlyTheSameDraftRevisionAndPersistsTheClear() = runTest {
        val disk = Disk()
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        editor.edit("send"); runCurrent(); val first = editor.begin()!!
        editor.edit("next"); runCurrent(); editor.complete(first, MessageCompletion.KEPT); runCurrent()
        assertEquals("next", disk.text); assertEquals("next", editor.state.value.composition.draft)
        val second = editor.begin()!!; editor.complete(second, MessageCompletion.KEPT); runCurrent()
        assertEquals("", disk.text); assertEquals("", editor.state.value.composition.draft)
        assertEquals(listOf("send", "next", ""), disk.writes)
    }

    @Test fun failedSigningAndStaleCompletionsNeverClearTheStoredDraft() = runTest {
        val disk = Disk()
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        editor.edit("send"); runCurrent(); val attempt = editor.begin()!!
        editor.complete(attempt.copy(session = "other"), MessageCompletion.KEPT)
        editor.complete(attempt, MessageCompletion.SIGNING_FAILED); runCurrent()
        assertEquals("send", disk.text); assertEquals(listOf("send"), disk.writes)
        assertEquals(MessageProblem.SIGNING, editor.state.value.composition.problem)
    }

    @Test fun closingIgnoresALateReadAndFurtherEditsOrSigning() = runTest {
        val gate = CompletableDeferred<Unit>()
        val disk = Disk("old").apply { beforeRead = { withContext(NonCancellable) { gate.await() } } }
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        editor.close(); val stopped = editor.state.value
        editor.edit("after close"); editor.readiness(MessageReadiness.SIGN_IN)
        gate.complete(Unit); runCurrent()
        assertEquals(stopped, editor.state.value); assertNull(editor.begin())
        assertEquals(emptyList<String>(), disk.writes)
    }

    @Test fun arbitraryDraftEditsKeepExactUtf16AndNeverAffectReadiness() = runTest {
        val disk = Disk()
        val editor = MessageDraftSession(initial, backgroundScope, disk); runCurrent()
        val random = Random(1857)
        repeat(80) {
            val text = CharArray(random.nextInt(1, 80)) { random.nextInt(65536).toChar() }.concatToString()
            editor.edit(text); runCurrent()
            assertEquals(text, disk.text); assertEquals(text, editor.state.value.composition.draft)
            assertEquals(MessageReadiness.READY, editor.state.value.composition.readiness)
        }
        editor.readiness(MessageReadiness.SIGN_IN)
        assertFalse(editor.state.value.composition.canSubmit)
    }

    private inner class Disk(var text: String = "") : DraftPersistence {
        var generation = "generation"; var revision = "revision"
        var unreadable = false; var failRead = false; var failWrite = false
        var beforeRead: suspend () -> Unit = {}; var beforeWrite: suspend (String) -> Unit = {}
        var reads = 0; var replacements = 0; var attempts = 0
        var activeWrites = 0; var maxWrites = 0; var writes = emptyList<String>()
        override suspend fun read(scope: DraftScope): DraftSnapshot {
            reads++; assertEquals(this@MessageDraftSessionTest.scope, scope); beforeRead()
            if (failRead) throw DraftUnavailable()
            if (unreadable) throw DraftUnreadable(DraftReplacement(scope, generation))
            return snapshot()
        }
        override suspend fun write(previous: DraftSnapshot, text: String): DraftSnapshot? {
            attempts++
            if (previous.generation != generation || previous.revision != revision) return null
            return save(text)
        }
        override suspend fun replace(previous: DraftReplacement, text: String): DraftSnapshot? {
            replacements++
            if (previous.generation != generation || !unreadable) return null
            return save(text)
        }
        private suspend fun save(value: String): DraftSnapshot {
            activeWrites++; maxWrites = maxOf(maxWrites, activeWrites)
            try {
                beforeWrite(value)
                if (failWrite) throw DraftUnavailable()
                text = value; revision += "r"; unreadable = false; writes = writes + value
                return snapshot()
            } finally { activeWrites-- }
        }
        private fun snapshot() = DraftSnapshot(scope, text, generation, revision)
    }
}
