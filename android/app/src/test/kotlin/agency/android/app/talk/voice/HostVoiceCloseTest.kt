package agency.android.app.talk.voice

import agency.android.app.enrollment.KeyScope
import agency.android.app.talk.drafts.FileMessageDraftStore
import agency.android.app.talk.host.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.*
import agency.android.client.talk.MessageSendResult
import agency.android.talk.composer.*
import java.io.File
import java.time.Clock
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder

/** Criteria for #1857: disconnect closes UI resources before joining background work. */
@OptIn(ExperimentalCoroutinesApi::class)
class HostVoiceCloseTest {
    @get:Rule val temporary = TemporaryFolder()
    @Test fun `closing rejects new work before synchronous subscribers run and notifies only once`() = runTest {
        val host = host(backgroundScope, StandardTestDispatcher(testScheduler))
        var calls = 0
        assertTrue(host.isOpen())
        host.onClosed { assertFalse(host.isOpen()); calls++ }
        val remove = host.onClosed { fail("Removed subscription") }
        remove()
        val joined = host.close()
        assertEquals(1, calls)
        assertFalse(host.isOpen())
        host.close(); assertEquals(1, calls)
        host.onClosed { calls++ }
        assertEquals(2, calls)
        joined.join()
    }

    private fun host(jobs: CoroutineScope, dispatcher: CoroutineDispatcher): HostMessages {
        val storage = HostTalkStorage(FileMessageStore(File(temporary.root, "messages"), syncDirectory = {}),
            FileMessageDraftStore(File(temporary.root, "drafts"), syncDirectory = {}),
            FileTalkRetirements(File(temporary.root, "retirements"), syncDirectory = {}))
        val port = object : MessageHostPort {
            override suspend fun refresh() = emptyMap<String, MessageReadiness>()
            override suspend fun authorized(message: KeptMessage) = false
            override suspend fun send(message: KeptMessage): MessageSendResult = error("No send")
            override suspend fun sign(submission: MessageSubmission): KeptMessage = error("No signing")
        }
        return HostMessages(KeyScope("https://example.test", "alice"), jobs, storage, port,
            Clock.systemUTC(), dispatcher, { true }, {})
    }
}
