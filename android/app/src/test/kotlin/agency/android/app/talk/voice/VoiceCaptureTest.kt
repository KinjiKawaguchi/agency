package agency.android.app.talk.voice

import agency.android.talk.voice.VoiceMode

import agency.android.client.talk.ConversationKey
import agency.android.talk.voice.VoiceLanguage
import android.speech.RecognitionListener
import android.speech.SpeechRecognizer
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #1857: gates, callback identity and terminal cleanup precede any draft edit. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class VoiceCaptureTest {
    @Test fun `creation and reconciliation never start recognition without a press`() {
        val f = CaptureFixture()
        f.capture.reconcile()
        assertTrue(f.sessions.isEmpty())
        assertFalse(f.capture.state.value.listening)
        assertEquals(VoicePress.STARTED, f.capture.press())
        assertEquals(listOf(VoiceMode.SERVICE), f.modes)
        assertEquals(VoiceLanguage.ENGLISH, f.sessions.single().language)
    }

    @Test fun `service consent enabled permission and a visible target each independently gate creation`() {
        for ((gate, result) in listOf(
            readyGate().copy(enabled = false) to VoicePress.SETTINGS,
            readyGate().copy(selections = serviceChoices(false)) to VoicePress.SETTINGS,
            readyGate().copy(microphoneAllowed = false) to VoicePress.PERMISSION,
            readyGate().copy(target = null) to VoicePress.UNAVAILABLE,
            readyGate().copy(availability = VoiceAvailability(false, false)) to VoicePress.UNAVAILABLE,
        )) {
            val f = CaptureFixture(gate)
            assertEquals(result, f.capture.press())
            assertTrue(f.sessions.isEmpty())
            f.gate = readyGate(); f.capture.reconcile()
            assertTrue("a grant alone is not a press", f.sessions.isEmpty())
        }
    }

    @Test fun `local capture needs permission but no service consent and never falls back`() {
        val f = CaptureFixture(readyGate().copy(selections = VoiceSelections()))
        assertEquals(VoicePress.STARTED, f.capture.press())
        assertEquals(listOf(VoiceMode.LOCAL), f.modes)
        f.sessions.single().listener.onError(SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE)
        assertEquals(VoiceFailure.LANGUAGE, f.capture.state.value.failure)
        assertEquals(listOf(VoiceMode.LOCAL), f.modes)
        assertEquals(1, f.sessions.single().closes)
    }

    @Test fun `partial stays separate final edits once and callbacks after finish are ignored`() {
        val f = CaptureFixture(); f.capture.press()
        val session = f.sessions.single()
        session.listener.onPartialResults(answer("guess"))
        assertEquals("guess", f.capture.state.value.partial)
        assertTrue(f.finals.isEmpty())
        session.listener.onResults(answer("words"))
        session.listener.onResults(answer("duplicate"))
        assertEquals(listOf(readyGate().target!! to "words"), f.finals)
        assertEquals(VoiceCaptureState(), f.capture.state.value)
        assertEquals(1, session.closes)
    }

    @Test fun `each target dimension and every revoked gate discards late text and closes the service`() {
        val original = readyGate(); val target = original.target!!
        val targets = listOf(target.copy(home = "https://other.example.test"), target.copy(account = "other"),
            target.copy(session = "renewed"), target.copy(conversation = target.conversation.copy(talkWith = "other")),
            target.copy(draftRevision = 2), target.copy(cursor = 7), target.copy(language = VoiceLanguage.JAPANESE))
        val changed = targets.map { original.copy(target = it) } + listOf(
            original.copy(target = null), original.copy(enabled = false), original.copy(selections = serviceChoices(false)),
            original.copy(microphoneAllowed = false), original.copy(selections = VoiceSelections()))
        for (gate in changed) {
            val f = CaptureFixture(); f.capture.press(); val session = f.sessions.single()
            f.gate = gate
            session.listener.onResults(answer("stale"))
            assertTrue(f.finals.isEmpty())
            f.capture.reconcile()
            assertEquals(1, session.closes)
            assertFalse(f.capture.state.value.listening)
        }
    }

    @Test fun `stop invalidates before close and a replacement capture rejects the old listener`() {
        val f = CaptureFixture(); f.capture.press(); val old = f.sessions.single()
        old.onClose = { old.onClose = {}; old.listener.onResults(answer("from close")) }
        assertEquals(VoicePress.STOPPED, f.capture.press())
        assertTrue(f.finals.isEmpty())
        f.capture.press()
        old.listener.onResults(answer("from old capture"))
        assertTrue(f.finals.isEmpty())
        assertTrue(f.capture.state.value.listening)
        f.sessions.last().listener.onResults(answer("current"))
        assertEquals(listOf(readyGate().target!! to "current"), f.finals)
    }

    @Test fun `creation failure never switches mode and a changed gate cannot start the created service`() {
        val failed = CaptureFixture(readyGate().copy(selections = VoiceSelections()))
        failed.onCreate = { throw SecurityException("provider text") }
        failed.capture.press()
        assertEquals(listOf(VoiceMode.LOCAL), failed.modes)
        assertEquals(VoiceFailure.MICROPHONE, failed.capture.state.value.failure)
        val changed = CaptureFixture()
        changed.onCreate = { changed.gate = changed.gate.copy(microphoneAllowed = false) }
        changed.capture.press()
        assertEquals(0, changed.sessions.single().starts)
        assertEquals(1, changed.sessions.single().closes)
    }

    @Test fun `start failure releases resources and close is permanent even if resource cleanup throws`() {
        val f = CaptureFixture()
        f.onCreate = { f.sessions.last().onStart = { throw IllegalStateException("provider text") } }
        f.capture.press()
        assertEquals(VoiceFailure.FAILED, f.capture.state.value.failure)
        assertEquals(1, f.sessions.single().closes)
        f.onCreate = {}; f.capture.press()
        f.sessions.last().onClose = { throw IllegalStateException("cleanup") }
        f.capture.close(); f.capture.close(); f.capture.press()
        assertEquals(2, f.sessions.size)
        assertTrue(f.sessions.all { it.closes == 1 })
        assertFalse(f.capture.state.value.listening)
    }

    @Test fun `an explicit stop during terminal cleanup cancels pending final text`() {
        val f = CaptureFixture(); f.capture.press()
        f.sessions.single().onClose = { f.capture.stop() }
        f.sessions.single().listener.onResults(answer("stopped"))
        assertTrue(f.finals.isEmpty())
    }

    @Test fun `quiet end and failures close without text and a gate changed during close cannot edit`() {
        for (error in listOf(SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_NETWORK)) {
            val f = CaptureFixture(); f.capture.press()
            f.sessions.single().listener.onError(error)
            assertTrue(f.finals.isEmpty()); assertEquals(1, f.sessions.single().closes)
            assertEquals(if (error == SpeechRecognizer.ERROR_NO_MATCH) null else VoiceFailure.NETWORK,
                f.capture.state.value.failure)
        }
        val f = CaptureFixture(); f.capture.press()
        f.sessions.single().onClose = { f.gate = f.gate.copy(target = null) }
        f.sessions.single().listener.onResults(answer("too late"))
        assertTrue(f.finals.isEmpty())
    }
}

internal fun readyGate() = VoiceGate(VoiceTarget("https://home.example.test", "owner", "session-1",
    ConversationKey("acme", "app", "worker"), 1, 3, VoiceLanguage.ENGLISH), serviceChoices(true), true, VoiceAvailability(true, true), true)

internal fun serviceChoices(consented: Boolean) = VoiceSelections(
    VoiceSelection(VoiceMode.SERVICE, consented), VoiceSelection(VoiceMode.SERVICE, consented))

internal class CaptureFixture(var gate: VoiceGate = readyGate()) {
    val modes = mutableListOf<VoiceMode>()
    val sessions = mutableListOf<FakeVoiceSession>()
    val finals = mutableListOf<Pair<VoiceTarget, String>>()
    var onCreate: () -> Unit = {}
    val capture = VoiceCapture(VoiceFactory { mode ->
        modes.add(mode)
        FakeVoiceSession().also { sessions.add(it); onCreate() }
    }, { gate }, { target, words -> finals.add(target to words) })
}

internal class FakeVoiceSession : VoiceSession {
    lateinit var listener: RecognitionListener
    var language: VoiceLanguage? = null
    var starts = 0
    var closes = 0
    var onStart: () -> Unit = {}
    var onClose: () -> Unit = {}
    override fun start(language: VoiceLanguage, listener: RecognitionListener) {
        this.language = language; this.listener = listener; starts++; onStart()
    }
    override fun close() { closes++; onClose() }
}
