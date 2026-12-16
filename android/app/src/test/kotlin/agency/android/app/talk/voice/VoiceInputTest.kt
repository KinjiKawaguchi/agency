package agency.android.app.talk.voice

import agency.android.app.settings.voice.*
import agency.android.client.talk.ConversationKey
import agency.android.talk.composer.*
import agency.android.talk.voice.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import android.speech.SpeechRecognizer
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #1857: only an explicit microphone press starts a current, permitted capture. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class VoiceInputTest {
    @Test fun `settings consent and microphone permission are separate and never start by themselves`() {
        val f = InputFixture(); f.allowed = false
        assertEquals(VoicePress.SETTINGS, f.input.press())
        assertTrue(f.input.state.value.settingsOpen)
        f.input.agree(VoiceLanguage.ENGLISH, f.service); f.input.dismissSettings()
        assertTrue(f.sessions.isEmpty())
        assertFalse(f.input.state.value.settingsOpen)
        assertEquals(VoicePress.PERMISSION, f.input.press())
        f.input.permissionResult(false)
        assertTrue(f.input.state.value.permissionRefused)
        assertEquals(VoicePress.PERMISSION, f.input.press())
        f.allowed = true; f.input.permissionResult(true); f.input.reconcile()
        assertFalse(f.input.state.value.permissionRefused)
        assertTrue(f.sessions.isEmpty())
        assertEquals(VoicePress.STARTED, f.input.press())
        assertEquals(1, f.sessions.size)
    }

    @Test fun `permission restored in Android settings clears the notice only on a new press`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL; f.allowed = false
        assertEquals(VoicePress.PERMISSION, f.input.press())
        f.input.permissionResult(false)
        assertTrue(f.input.state.value.permissionRefused)
        f.allowed = true; f.input.reconcile()
        assertTrue(f.sessions.isEmpty())
        assertEquals(VoicePress.STARTED, f.input.press())
        assertFalse(f.input.state.value.permissionRefused)
    }

    @Test fun `off opens settings and changing language never carries service consent across`() {
        val f = InputFixture(); f.input.enabled(false)
        assertEquals(VoicePress.SETTINGS, f.input.press())
        f.input.enabled(true); f.input.agree(VoiceLanguage.ENGLISH, f.service); f.input.dismissSettings()
        f.input.language(VoiceLanguage.JAPANESE)
        assertEquals(VoicePress.SETTINGS, f.input.press())
        assertTrue(f.sessions.isEmpty())
        f.input.agree(VoiceLanguage.JAPANESE, f.service); f.input.dismissSettings(); f.input.press()
        assertEquals(VoiceLanguage.JAPANESE, f.sessions.single().language)
    }

    @Test fun `local recognition needs no service consent and no partial text reaches the draft`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL
        f.field.edit(TextFieldValue(f.composition.draft, TextRange(6)), f::edit)
        assertEquals(VoicePress.STARTED, f.input.press())
        val session = f.sessions.single()
        session.listener.onPartialResults(answer("guess"))
        assertEquals("guess", f.input.captureState.value.partial)
        assertTrue(f.writes.isEmpty())
        session.listener.onResults(answer("check"))
        assertEquals(listOf("Please check the build"), f.writes)
        assertEquals(TextRange(12), f.field.field(f.composition).selection)
        assertNull(f.composition.submission)
        assertNull(f.input.captureState.value.partial)
        assertEquals(1, session.closes)
        assertEquals(listOf(VoiceMode.LOCAL), f.modes)
    }

    @Test fun `typing or moving the cursor rejects final words before recomposition`() {
        for (change in listOf<(InputFixture) -> Unit>(
            { it.edit("New words") },
            { it.field.edit(TextFieldValue(it.composition.draft, TextRange(3)), it::edit) },
            { it.composition = it.composition.copy(session = "other") },
            { it.composition = it.composition.copy(scope = it.composition.scope.copy(account = "bob")) },
            { it.visible = false }, { it.allowed = false },
        )) {
            val f = InputFixture(); f.mode = VoiceMode.LOCAL; f.input.press()
            val session = f.sessions.single(); change(f)
            val before = f.writes
            session.listener.onResults(answer("late")); f.input.reconcile()
            assertEquals(before, f.writes)
            assertFalse(f.input.captureState.value.listening)
            assertEquals(1, session.closes)
        }
    }

    @Test fun `setting changes stop before persistence even when changed back`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL; f.input.press()
        val session = f.sessions.single()
        f.onStore = { session.listener.onResults(answer("during setting write")) }
        f.input.enabled(false); f.input.enabled(true)
        session.listener.onResults(answer("after setting write"))
        assertTrue(f.writes.isEmpty())
        assertEquals(1, session.closes)
        assertEquals(1, f.sessions.size)
    }

    @Test fun `Send stops before its callback and late results never change the signed draft`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL; f.input.press()
        val session = f.sessions.single()
        session.onClose = { session.listener.onResults(answer("during stop")) }
        var sends = 0
        f.input.submit {
            assertEquals(1, session.closes)
            session.listener.onResults(answer("after stop"))
            assertEquals("Please the build", f.composition.draft)
            sends++
        }
        assertEquals(1, sends); assertTrue(f.writes.isEmpty())
    }

    @Test fun `background stop and disposal reject callbacks and disposal also rejects permission answers`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL; f.input.press()
        val old = f.sessions.single(); f.input.stop()
        old.listener.onResults(answer("background"))
        f.input.press(); val next = f.sessions.last(); f.input.close()
        next.listener.onResults(answer("disposed")); f.input.press()
        f.input.permissionResult(false)
        assertTrue(f.writes.isEmpty()); assertEquals(2, f.sessions.size)
        assertEquals(listOf(1, 1), f.sessions.map { it.closes })
        assertFalse(f.input.state.value.permissionRefused)
    }

    @Test fun `unavailable selected mode opens settings without switching or granting consent`() {
        val f = InputFixture(); f.mode = VoiceMode.LOCAL
        f.available = VoiceAvailability(local = false, service = true)
        assertEquals(VoicePress.UNAVAILABLE, f.input.press())
        assertTrue(f.input.state.value.settingsOpen)
        assertTrue(f.sessions.isEmpty())
        f.input.mode(VoiceMode.SERVICE)
        assertEquals(VoicePress.SETTINGS, f.input.press())
        f.input.agree(VoiceLanguage.ENGLISH, f.service); f.input.dismissSettings()
        assertEquals(VoicePress.STARTED, f.input.press())
        assertEquals(listOf(VoiceMode.SERVICE), f.modes)
    }

    @Test fun `mode and language changes stop before persistence and cannot revive the lease`() {
        for (change in listOf<(VoiceInput) -> Unit>(
            { it.mode(VoiceMode.SERVICE); it.mode(VoiceMode.LOCAL) },
            { it.language(VoiceLanguage.JAPANESE); it.language(VoiceLanguage.ENGLISH) },
        )) {
            val f = InputFixture(); f.mode = VoiceMode.LOCAL; f.input.press()
            val session = f.sessions.single()
            f.onStore = { session.listener.onResults(answer("during write")) }
            change(f.input)
            session.listener.onResults(answer("after write"))
            assertTrue(f.writes.isEmpty()); assertEquals(1, session.closes)
            assertEquals(1, f.sessions.size)
        }
    }

    @Test fun `fixed failures leave the text editable and never fall back to another service`() {
        val cases = listOf(SpeechRecognizer.ERROR_NETWORK to VoiceFailure.NETWORK,
            SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE to VoiceFailure.LANGUAGE,
            SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS to VoiceFailure.MICROPHONE,
            SpeechRecognizer.ERROR_CLIENT to VoiceFailure.FAILED, SpeechRecognizer.ERROR_NO_MATCH to null)
        for ((code, expected) in cases) {
            val f = InputFixture(); f.mode = VoiceMode.LOCAL; f.input.press()
            f.sessions.single().listener.onError(code)
            assertEquals(expected, f.input.captureState.value.failure)
            f.edit("Typed after failure"); assertTrue(f.composition.canSubmit)
            assertEquals(listOf(VoiceMode.LOCAL), f.modes)
            f.input.dismissNotice(); assertNull(f.input.captureState.value.failure)
        }
    }
}

internal class InputFixture {
    var composition = MessageComposition(MessageScope("https://example.test", "alice",
        ConversationKey("acme", "app", "builder")), "Builder", MessageReadiness.READY,
        draft = "Please the build", session = "session")
    val field = MessageEditor(composition)
    var service: VoiceService? = VoiceService("example.speech")
    var visible = true
    var allowed = true
    var available = VoiceAvailability(local = true, service = true)
    var mode: VoiceMode
        get() = preferences.state.value.mode(VoiceLanguage.ENGLISH)
        set(value) { preferences.setMode(VoiceLanguage.ENGLISH, value) }
    var onStore: () -> Unit = {}
    var writes = emptyList<String>()
    val preferences = VoicePreferences(object : VoiceChoiceStore {
        override fun read(): String? = VoiceChoices().choose(VoiceLanguage.ENGLISH, VoiceMode.SERVICE)
            .choose(VoiceLanguage.JAPANESE, VoiceMode.SERVICE).encode()
        override fun write(value: String) { onStore() }
    })
    val sessions = mutableListOf<FakeVoiceSession>()
    val modes = mutableListOf<VoiceMode>()
    val input = VoiceInput(VoiceFactory { mode -> modes.add(mode); FakeVoiceSession().also(sessions::add) },
        field.spoken({ composition }, ::edit), preferences, { visible }, { allowed }, { available }, { "en" }, { service })
    fun edit(text: String) { writes = writes + text; composition = composition.edit(text) }
}
