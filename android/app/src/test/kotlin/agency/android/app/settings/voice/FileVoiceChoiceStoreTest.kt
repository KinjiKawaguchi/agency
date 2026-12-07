package agency.android.app.settings.voice

import agency.android.talk.voice.*
import java.io.File
import java.io.IOException
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class FileVoiceChoiceStoreTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test fun `fresh storage writes only fixed choices and a reopened reader keeps them`() {
        val directory = File(temporary.root, "choices")
        val store = FileVoiceChoiceStore(directory)
        assertNull(store.read())
        assertFalse(directory.exists())
        val choices = VoiceChoices(false, VoiceLanguage.JAPANESE, japaneseConsent = true)
        store.write(choices.encode())
        assertEquals(choices, VoiceChoices.decode(FileVoiceChoiceStore(directory).read()))
        assertEquals(listOf("voice-choices"), directory.listFiles()!!.map { it.name })
        assertEquals(5, directory.listFiles()!!.single().length().toInt())
    }

    @Test fun `a write interrupted before replacement cannot turn fresh or existing consent on`() {
        val directory = temporary.newFolder()
        var fail = false
        val store = FileVoiceChoiceStore(directory) { if (fail) throw IOException("test fault") else it.fd.sync() }
        fail = true
        val preferences = VoicePreferences(store)
        preferences.agree(VoiceLanguage.ENGLISH, "example.speech")
        assertTrue(preferences.state.value.englishConsent)
        assertNull(FileVoiceChoiceStore(directory).read())
        assertTrue(directory.listFiles()!!.isEmpty())
        fail = false
        store.write(VoiceChoices(japaneseConsent = true).encode())
        fail = true
        VoicePreferences(store).agree(VoiceLanguage.ENGLISH, "example.speech")
        assertEquals(VoiceChoices(japaneseConsent = true), VoiceChoices.decode(FileVoiceChoiceStore(directory).read()))
        assertEquals(1, directory.listFiles()!!.size)
    }

    @Test fun `oversized corrupt and interrupted files never grant consent or get silently replaced`() {
        val directory = temporary.newFolder()
        val target = File(directory, "voice-choices")
        for (raw in listOf("11-11extra", "21-11", "11-j1", "a".repeat(200_000))) {
            target.writeText(raw)
            assertEquals(VoiceChoices(), VoicePreferences(FileVoiceChoiceStore(directory)).state.value)
            assertEquals(raw, target.readText())
        }
        target.delete()
        File(directory, "voice-choices.tmp").writeText("11-11")
        assertNull(FileVoiceChoiceStore(directory).read())
    }

    @Test fun `the writer refuses values outside the choice vocabulary before touching disk`() {
        val directory = temporary.newFolder()
        val store = FileVoiceChoiceStore(directory)
        assertThrows(IllegalArgumentException::class.java) { store.write("message text") }
        assertTrue(directory.listFiles()!!.isEmpty())
    }
}
