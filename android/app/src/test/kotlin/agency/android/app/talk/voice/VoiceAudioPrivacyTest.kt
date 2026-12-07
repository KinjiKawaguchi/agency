package agency.android.app.talk.voice

import agency.android.app.talk.drafts.*
import agency.android.app.talk.host.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.storage.*
import agency.android.client.talk.*
import agency.android.talk.composer.*
import agency.android.talk.voice.*
import android.app.Application
import java.io.File
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.*
import org.junit.*
import org.junit.Assert.*
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLog

/** Criteria for #1857: final text is the only recognition output that can enter the sending host. */
@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = Application::class)
class VoiceAudioPrivacyTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test fun `audio callbacks retain nothing and touch no store log or network before or after text`() = runTest {
        val f = AudioFixture(temporary.root, backgroundScope, StandardTestDispatcher(testScheduler))
        runCurrent()
        val editor = f.host.editor(f.key, "Worker"); runCurrent()
        val listener = TextRecognitionListener({ true }) { event ->
            if (event is VoiceEvent.Final) {
                val draft = editor.state.value.composition.draft
                editor.edit(spokenInto(draft, draft.length, event.text, VoiceLanguage.ENGLISH).text)
            }
        }
        val before = files(temporary.root)
        val buffers = listOf(ByteArray(32) { 0x53 }, ByteArray(1024 * 1024) { (it % 251).toByte() })
        assertAudioSilent(f, listener, buffers)
        listener.onPartialResults(answer("not final")); runCurrent()
        assertAudioSilent(f, listener, buffers)
        assertEquals("", editor.state.value.composition.draft)
        assertEquals(before, files(temporary.root))
        listener.onResults(answer("final words")); runCurrent()
        assertAudioSilent(f, listener, buffers)
        assertEquals("final words", f.drafts.read(DraftScope(f.fixture.scope, f.key)).text)
        assertEquals(before.filterKeys { !it.startsWith("drafts/") },
            files(temporary.root).filterKeys { !it.startsWith("drafts/") })
        f.host.submit(f.key); runCurrent()
        assertEquals(listOf("final words"), f.signatures)
        assertEquals(1, f.posts.size)
        assertEquals(f.settingsBefore, f.settings.all)
        f.host.close().join()
    }

    private fun assertAudioSilent(f: AudioFixture, listener: TextRecognitionListener, buffers: List<ByteArray>) {
        val before = files(temporary.root)
        val logs = logLines()
        repeat(4) { for (buffer in buffers) {
            val original = buffer.clone()
            listener.onBufferReceived(buffer)
            assertArrayEquals(original, buffer)
            assertNoAudioField(listener)
        } }
        assertEquals(before, files(temporary.root))
        assertEquals(f.settingsBefore, f.settings.all)
        assertEquals(logs, logLines())
        assertTrue(f.signatures.isEmpty())
        assertTrue(f.posts.isEmpty())
    }

    private fun files(root: File) = root.walkTopDown().filter { it.isFile }.associate {
        it.relativeTo(root).invariantSeparatorsPath to it.readBytes().toList()
    }
    private fun logLines() = ShadowLog.getLogs().map { "${it.type}:${it.tag}:${it.msg}" }

    /** Observe private retention too: an unused field or list still breaks the no-audio contract. */
    private fun assertNoAudioField(listener: TextRecognitionListener) {
        fun containsAudio(value: Any?): Boolean = when (value) {
            is ByteArray -> true
            is Iterable<*> -> value.any(::containsAudio)
            is Array<*> -> value.any(::containsAudio)
            is Map<*, *> -> value.keys.any(::containsAudio) || value.values.any(::containsAudio)
            else -> false
        }
        for (field in listener.javaClass.declaredFields) {
            field.isAccessible = true
            assertFalse("audio retained in ${field.name}", containsAudio(field.get(listener)))
        }
    }
}

private class AudioFixture(root: File, scope: kotlinx.coroutines.CoroutineScope,
    dispatcher: kotlinx.coroutines.CoroutineDispatcher,
) {
    val fixture = MessageStoreFixture()
    val key = ConversationKey("acme", "app", "worker-7")
    val messages = FileMessageStore(File(root, "messages"), syncDirectory = {}).apply {
        write(read(fixture.scope), listOf(fixture.entry(phase = MessagePhase.STOPPED)))
    }
    val drafts = FileMessageDraftStore(File(root, "drafts"), syncDirectory = {})
    val retirements = FileTalkRetirements(File(root, "retirements"), syncDirectory = {})
    val settings = RuntimeEnvironment.getApplication().getSharedPreferences("voice-test", 0).apply {
        check(edit().putString("language", "en-US").putBoolean("agreed", true).commit())
    }
    val settingsBefore = settings.all.toMap()
    val posts = mutableListOf<String>()
    val signatures = mutableListOf<String>()
    private val port = object : MessageHostPort {
        override suspend fun refresh() = mapOf("acme" to MessageReadiness.READY)
        override suspend fun authorized(message: KeptMessage) = true
        override suspend fun sign(submission: MessageSubmission): KeptMessage {
            signatures.add(submission.text)
            return fixture.entry(id = "11111111111111111111111111111111", text = submission.text)
        }
        override suspend fun send(message: KeptMessage): MessageSendResult {
            posts.add(message.document)
            assertEquals("final words", message.content().text)
            return MessageSendResult.Accepted
        }
    }
    val host = HostMessages(fixture.scope, scope, HostTalkStorage(messages, drafts, retirements), port,
        Clock.fixed(Instant.parse("2026-12-04T00:00:01Z"), ZoneOffset.UTC), dispatcher, { true }, {})
}
