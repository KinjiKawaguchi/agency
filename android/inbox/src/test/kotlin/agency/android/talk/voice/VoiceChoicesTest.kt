package agency.android.talk.voice

import org.junit.Assert.*
import org.junit.Test

class VoiceChoicesTest {
    @Test fun `nothing chosen follows the page language without consent`() {
        val choices = VoiceChoices()
        assertTrue(choices.enabled)
        assertEquals(VoiceLanguage.JAPANESE, choices.spokenLanguage("ja"))
        assertEquals(VoiceLanguage.ENGLISH, choices.spokenLanguage("en"))
        assertTrue(VoiceLanguage.entries.none({ choices.consented(it, "example.speech") }))
        assertEquals(VoiceLanguage.ENGLISH, choices.copy(language = VoiceLanguage.ENGLISH).spokenLanguage("ja"))
    }

    @Test fun `agreement belongs only to the chosen language and changing or disabling never grants it`() {
        for (language in VoiceLanguage.entries) {
            val original = VoiceChoices()
            val agreed = original.agree(language, "example.speech")
            assertTrue(agreed.consented(language, "example.speech"))
            assertFalse(original.consented(language, "example.speech"))
            val other = VoiceLanguage.entries.single { it != language }
            assertFalse(agreed.copy(language = other).consented(other, "example.speech"))
            assertFalse(original.copy(enabled = false).copy(enabled = true).consented(language, "example.speech"))
            assertTrue(agreed.copy(enabled = false).consented(language, "example.speech"))
            assertEquals(agreed, agreed.agree(language, "example.speech"))
        }
    }

    @Test fun `every supported choice round trips and every other bounded record is refused`() {
        val choices = listOf(null, *VoiceLanguage.entries.toTypedArray()).flatMap { language ->
            listOf(false, true).flatMap { enabled -> listOf(false, true).flatMap { ja ->
                listOf(false, true).map { en -> VoiceChoices(enabled, language, ja, en) }
            } }
        }
        val encodings = choices.associateBy { it.encode() }
        assertEquals(24, encodings.size)
        choices.forEach { assertEquals(it, VoiceChoices.decode(it.encode())) }
        // Exhaust every five-character record over the complete format alphabet plus invalid representatives.
        val alphabet = "01-je2x"
        fun check(prefix: String) {
            if (prefix.length == 5) assertEquals(prefix, encodings[prefix], VoiceChoices.decode(prefix))
            else alphabet.forEach { check(prefix + it) }
        }
        check("")
        listOf(null, "", "11-00\n", "11-00 ", "11-00".repeat(100), "11-\u000000", "11-０0")
            .forEach { assertNull(VoiceChoices.decode(it)) }
    }
}
