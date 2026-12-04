package agency.android.talk.voice

import org.junit.Assert.*
import org.junit.Test

class VoiceModesTest {
    @Test fun `mode choice belongs to a language and never grants service consent`() {
        for (language in VoiceLanguage.entries) {
            val original = VoiceChoices()
            val chosen = original.choose(language, VoiceMode.SERVICE)
            val other = VoiceLanguage.entries.single { it != language }
            assertEquals(VoiceMode.SERVICE, chosen.mode(language))
            assertEquals(VoiceMode.LOCAL, chosen.mode(other))
            assertEquals(VoiceMode.LOCAL, original.mode(language))
            assertFalse(chosen.consented(language, "example.speech"))
            assertEquals(VoiceMode.SERVICE, chosen.agree(language, "example.speech").mode(language))
            assertTrue(chosen.agree(language, "example.speech").choose(language, VoiceMode.LOCAL).consented(language, "example.speech"))
            assertEquals(VoiceMode.SERVICE, chosen.copy(enabled = false).copy(enabled = true).mode(language))
        }
    }

    @Test fun `all ninety six choices round trip and trailing or malformed mode records are refused`() {
        val encodings = mutableSetOf<String>()
        for (language in listOf(null, *VoiceLanguage.entries.toTypedArray())) for (enabled in listOf(false, true))
            for (ja in listOf(false, true)) for (en in listOf(false, true))
                for (jm in VoiceMode.entries) for (em in VoiceMode.entries) {
                    val choices = VoiceChoices(enabled, language, ja, en, jm, em)
                    val raw = choices.encode()
                    assertEquals(choices, VoiceChoices.decode(raw))
                    assertNull(VoiceChoices.decode(raw + "0"))
                    encodings.add(raw)
                }
        assertEquals(96, encodings.size)
        for (raw in listOf("21-110", "21-11000", "21-11x0", "21-110x", "21-11０0")) {
            assertNull(VoiceChoices.decode(raw))
        }
    }

    @Test fun `old records never choose service even when both languages already have consent`() {
        val old = VoiceChoices.decode("11-11")!!
        for (language in VoiceLanguage.entries) {
            assertEquals(VoiceMode.LOCAL, old.mode(language))
            assertFalse(old.consented(language, "example.speech"))
        }
    }
}
