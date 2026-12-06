package agency.android.app.settings.voice

import agency.android.talk.voice.*
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class VoiceServiceStoreTest {
    @get:Rule val temporary = TemporaryFolder()
    @Test fun `disk reopens the agreed package for each language without authorizing other apps`() {
        val store = FileVoiceChoiceStore(temporary.newFolder())
        val preferences = VoicePreferences(store)
        val longest = "a".repeat(255)
        preferences.agree(VoiceLanguage.ENGLISH, longest)
        preferences.agree(VoiceLanguage.JAPANESE, "example.speech")
        val reopened = VoicePreferences(store).state.value
        assertTrue(reopened.consented(VoiceLanguage.ENGLISH, longest))
        assertFalse(reopened.consented(VoiceLanguage.ENGLISH, "example.speech"))
        assertTrue(reopened.consented(VoiceLanguage.JAPANESE, "example.speech"))
        assertFalse(reopened.consented(VoiceLanguage.JAPANESE, longest))
        assertFalse(reopened.consented(VoiceLanguage.ENGLISH, null))
    }
}
