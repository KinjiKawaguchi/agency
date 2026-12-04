package agency.android.app.settings.voice

import agency.android.talk.voice.*
import java.io.File
import java.io.IOException
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class VoiceModeStoreTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test fun `explicit choices survive reopening without consent or changing the other language`() {
        val store = FileVoiceChoiceStore(temporary.newFolder())
        val preferences = VoicePreferences(store)
        preferences.setMode(VoiceLanguage.JAPANESE, VoiceMode.SERVICE)
        val reopened = VoicePreferences(store).state.value
        assertEquals(VoiceMode.SERVICE, reopened.mode(VoiceLanguage.JAPANESE))
        assertEquals(VoiceMode.LOCAL, reopened.mode(VoiceLanguage.ENGLISH))
        assertFalse(reopened.japaneseConsent)
        assertFalse(reopened.englishConsent)
        preferences.agree(VoiceLanguage.JAPANESE, "example.speech")
        assertTrue(VoicePreferences(store).state.value.japaneseConsent)
    }

    @Test fun `failed replacement keeps the running choice but reopening cannot invent it`() {
        val directory = temporary.newFolder()
        var fail = true
        val store = FileVoiceChoiceStore(directory) { if (fail) throw IOException("test") else it.fd.sync() }
        val preferences = VoicePreferences(store)
        preferences.setMode(VoiceLanguage.ENGLISH, VoiceMode.SERVICE)
        assertEquals(VoiceMode.SERVICE, preferences.state.value.mode(VoiceLanguage.ENGLISH))
        assertEquals(VoiceMode.LOCAL, VoicePreferences(store).state.value.mode(VoiceLanguage.ENGLISH))
        fail = false
        preferences.setEnabled(false)
        assertEquals(preferences.state.value, VoicePreferences(store).state.value)
    }

    @Test fun `full mode records are bounded and invalid values do not authorize anything`() {
        val directory = temporary.newFolder()
        val store = FileVoiceChoiceStore(directory)
        val choices = VoiceChoices(englishConsent = true, englishMode = VoiceMode.SERVICE)
        store.write(choices.encode())
        assertEquals(choices, VoicePreferences(store).state.value)
        val target = File(directory, "voice-choices")
        target.appendText("x".repeat(100_000))
        assertEquals(VoiceChoices(), VoicePreferences(store).state.value)
        assertTrue(store.read()!!.length <= VoiceChoices.MAX_BYTES + 1)
        assertTrue(target.length() > 100_000)
    }
}
