package agency.android.talk.voice

import org.junit.Assert.*
import org.junit.Test

/** Criteria for #1857: a language's agreement belongs to the named recognition app. */
class VoiceServiceConsentTest {
    @Test fun `another package never borrows agreement even after reopening`() {
        val packages = (0..15).map { "example.speech$it" }
        for (language in VoiceLanguage.entries) for (agreed in packages) {
            val choices = VoiceChoices().agree(language, agreed)
            val reopened = requireNotNull(VoiceChoices.decode(choices.encode()))
            for (current in packages) {
                assertEquals(current == agreed, reopened.consented(language, current))
                assertFalse(reopened.consented(VoiceLanguage.entries.single { it != language }, current))
            }
            assertFalse(reopened.consented(language, null))
        }
    }

    @Test fun `agreeing to a new service replaces only that language's consent`() {
        val choices = VoiceChoices().agree(VoiceLanguage.JAPANESE, "example.first")
            .agree(VoiceLanguage.ENGLISH, "example.first").agree(VoiceLanguage.ENGLISH, "example.second")
        assertTrue(choices.consented(VoiceLanguage.JAPANESE, "example.first"))
        assertFalse(choices.consented(VoiceLanguage.JAPANESE, "example.second"))
        assertFalse(choices.consented(VoiceLanguage.ENGLISH, "example.first"))
        assertTrue(choices.consented(VoiceLanguage.ENGLISH, "example.second"))
    }

    @Test fun `records with no service identity cannot authorize the current default`() {
        for (raw in listOf("11-11", "21-1111")) for (language in VoiceLanguage.entries) {
            assertFalse(requireNotNull(VoiceChoices.decode(raw)).consented(language, "example.speech"))
        }
    }

    @Test fun `service identity must be a bounded package name`() {
        for (value in listOf("", "example.speech\n", "a".repeat(256), "example/speech", "example.音声")) {
            assertThrows(IllegalArgumentException::class.java) { VoiceChoices().agree(VoiceLanguage.ENGLISH, value) }
        }
    }
}
