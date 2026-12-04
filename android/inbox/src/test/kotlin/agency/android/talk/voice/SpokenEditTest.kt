package agency.android.talk.voice

import agency.android.talk.composer.messageDraft
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #1857: recognition edits the field without interpreting or submitting its words. */
class SpokenEditTest {
    @Test fun `English phrases enter at the cursor with one joining space`() {
        assertEquals(SpokenEdit("Please check the build", 12),
            spokenInto("Please the build", 6, " check ", VoiceLanguage.ENGLISH))
        val first = spokenInto("Please", 6, "check the build", VoiceLanguage.ENGLISH)
        assertEquals(SpokenEdit("Please check the build", 22), first)
        assertEquals(SpokenEdit("Please check the build and tell me", 34),
            spokenInto(first.text, first.cursor, "and tell me", VoiceLanguage.ENGLISH))
        assertEquals(SpokenEdit("Please\ncheck", 12),
            spokenInto("Please\n", 7, "check", VoiceLanguage.ENGLISH))
    }

    @Test fun `Japanese phrases join without an English space and preserve the suffix`() {
        assertEquals(SpokenEdit("お願いビルドを確認して。", 11),
            spokenInto("お願い。", 3, " ビルドを確認して ", VoiceLanguage.JAPANESE))
        assertEquals(SpokenEdit("😀確認して。", 6),
            spokenInto("😀。", 2, "確認して", VoiceLanguage.JAPANESE))
    }

    @Test fun `blank recognition does not edit and cursor bounds are clamped`() {
        for (language in VoiceLanguage.entries) {
            for (cursor in listOf(Int.MIN_VALUE, -1, 0, 2, 20, Int.MAX_VALUE)) {
                assertEquals(SpokenEdit("Hello", cursor.coerceIn(0, 5)),
                    spokenInto("Hello", cursor, " \n\t\uFEFF", language))
            }
            assertEquals(SpokenEdit("Firstlast", 5), spokenInto("last", -1, "First", language))
        }
        assertEquals(SpokenEdit("last First", 10), spokenInto("last", Int.MAX_VALUE, "First", VoiceLanguage.ENGLISH))
    }

    @Test fun `recognition uses the same ECMAScript whitespace as the web`() {
        val spaces = listOf(9, 10, 11, 12, 13, 32, 160, 5760) + (8192..8202) +
            listOf(8232, 8233, 8239, 8287, 12288, 65279)
        for (code in spaces) {
            val space = code.toChar()
            assertEquals(SpokenEdit("a${space}b", 3),
                spokenInto("a$space", 2, "${space}b$space", VoiceLanguage.ENGLISH))
            assertEquals(SpokenEdit("a", 1), spokenInto("a", 1, "$space", VoiceLanguage.JAPANESE))
        }
        for (code in listOf(0x85, 0x1c, 0x1d, 0x1e, 0x1f, 0x200b)) {
            val char = code.toChar()
            assertEquals(SpokenEdit("a$char ${char}b$char", 6),
                spokenInto("a$char", 2, "${char}b$char", VoiceLanguage.ENGLISH))
        }
    }

    @Test fun `spoken commands stay literal and a long result is not silently cut`() {
        val words = "<b>send</b> & \"sign now\""
        assertEquals(SpokenEdit(words, words.length), spokenInto("", 0, words, VoiceLanguage.ENGLISH))
        val result = spokenInto("", 0, "😀".repeat(4001), VoiceLanguage.JAPANESE)
        assertEquals(8002, result.text.length)
        assertEquals(8002, result.cursor)
        assertEquals(4001, messageDraft(result.text).characters)
        assertNotNull(messageDraft(result.text).problem)
    }

    @Test fun `generated edits preserve both sides and place the cursor after only the inserted words`() {
        val before = listOf("", "a", "日本語", "😀", "a ", "a\n", "a\u00a0")
        val after = listOf("", " tail", "。", "😀", "\nnext")
        val phrases = listOf("word", "日本語", "😀", "<send>", "one\ntwo")
        for (language in VoiceLanguage.entries) for (left in before) for (right in after) for (phrase in phrases) {
            val gap = if (language == VoiceLanguage.ENGLISH && left in listOf("a", "日本語", "😀")) " " else ""
            val result = spokenInto(left + right, left.length, " $phrase ", language)
            assertEquals(left + gap + phrase + right, result.text)
            assertEquals(left.length + gap.length + phrase.length, result.cursor)
            assertEquals(right, result.text.substring(result.cursor))
        }
    }
}
