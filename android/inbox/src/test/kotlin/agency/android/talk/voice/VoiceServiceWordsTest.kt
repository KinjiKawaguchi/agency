package agency.android.talk.voice

import agency.android.talk.TalkWords
import org.junit.Assert.*
import org.junit.Test

class VoiceServiceWordsTest {
    @Test fun `another apps label is printable bounded text and not markup`() {
        val name = "Speech\n\u202E<b>name</b>" + "😀".repeat(100)
        val shown = requireNotNull(VoiceService("example.speech", name).shownName())
        assertFalse(shown.contains('\n'))
        assertFalse(shown.contains('\u202E'))
        assertTrue(shown.contains("<b>name</b>"))
        assertEquals(80, shown.codePointCount(0, shown.length))
        assertFalse(shown.last().isHighSurrogate())
    }

    @Test fun `labels are optional and both languages name the actual service without placeholders`() {
        for (language in listOf("en", "ja")) {
            val words = TalkWords.forLanguage(language)
            val plain = if (language == "ja") "標準の音声認識サービス" else "Default speech recognition service"
            for (label in listOf(null, "", "   ")) {
                assertEquals(plain, voiceServiceWords(words, "voice.service", VoiceService("example.speech", label)))
                val note = voiceServiceWords(words, "voice.note", VoiceService("example.speech", label))
                assertFalse(note.contains("{app}")); assertFalse(note.contains("Unknown"))
                assertFalse(note.contains("never receives")); assertFalse(note.contains("届くことはなく"))
            }
            val named = voiceServiceWords(words, "voice.service", VoiceService("example.speech", "Example Speech"))
            assertEquals(if (language == "ja") "$plain（Example Speech）" else "$plain (Example Speech)", named)
            val note = voiceServiceWords(words, "voice.note", VoiceService("example.speech", "Example Speech"))
            assertTrue(note.contains("Example Speech"))
            assertTrue(note.contains(if (language == "ja") "メッセージを送ったときだけ" else "only when you send the message"))
        }
    }
}
