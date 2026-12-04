package agency.android.app.settings.voice

import agency.android.talk.voice.*
import org.junit.Assert.*
import org.junit.Test

class VoicePreferencesTest {
    @Test fun `opening never writes or invents consent from missing broken or unreadable preferences`() {
        for (stored in listOf(null, "", "yes", "11-11junk", "21-11")) {
            val disk = MemoryVoiceChoices(stored)
            assertEquals(VoiceChoices(), VoicePreferences(disk).state.value)
            assertEquals(0, disk.writes)
            assertEquals(stored, disk.raw)
        }
        assertEquals(VoiceChoices(), VoicePreferences(MemoryVoiceChoices().apply { failRead = true }).state.value)
    }

    @Test fun `choices and per language consent survive a fresh owner without making permission a preference`() {
        val disk = MemoryVoiceChoices()
        val preferences = VoicePreferences(disk)
        preferences.setLanguage(VoiceLanguage.JAPANESE)
        preferences.agree(VoiceLanguage.JAPANESE, "example.speech")
        preferences.setEnabled(false)
        val expected = VoiceChoices(false, VoiceLanguage.JAPANESE, japaneseConsent = true, japaneseService = "example.speech")
        assertEquals(expected, preferences.state.value)
        assertEquals(expected, VoicePreferences(disk).state.value)
        assertEquals(3, disk.writes)
        assertFalse(preferences.state.value.consented(VoiceLanguage.ENGLISH, "example.speech"))
    }

    @Test fun `a failed write keeps choices in memory only and a later write can keep them`() {
        val disk = MemoryVoiceChoices().apply { failWrite = true }
        val preferences = VoicePreferences(disk)
        preferences.agree(VoiceLanguage.ENGLISH, "example.speech")
        preferences.setLanguage(VoiceLanguage.ENGLISH)
        assertTrue(preferences.state.value.consented(VoiceLanguage.ENGLISH, "example.speech"))
        assertFalse(VoicePreferences(disk).state.value.consented(VoiceLanguage.ENGLISH, "example.speech"))
        disk.failWrite = false
        preferences.setEnabled(false)
        assertEquals(preferences.state.value, VoicePreferences(disk).state.value)
    }

    @Test fun `failure does not invent consent for another language from a previously saved choice`() {
        val disk = MemoryVoiceChoices()
        val preferences = VoicePreferences(disk)
        preferences.agree(VoiceLanguage.JAPANESE, "example.speech")
        disk.failWrite = true
        preferences.agree(VoiceLanguage.ENGLISH, "example.speech")
        assertTrue(preferences.state.value.consented(VoiceLanguage.ENGLISH, "example.speech"))
        val reopened = VoicePreferences(disk).state.value
        assertTrue(reopened.consented(VoiceLanguage.JAPANESE, "example.speech"))
        assertFalse(reopened.consented(VoiceLanguage.ENGLISH, "example.speech"))
    }
}

private class MemoryVoiceChoices(var raw: String? = null) : VoiceChoiceStore {
    var writes = 0
    var failRead = false
    var failWrite = false
    override fun read(): String? { check(!failRead); return raw }
    override fun write(value: String) { writes++; check(!failWrite); raw = value }
}
