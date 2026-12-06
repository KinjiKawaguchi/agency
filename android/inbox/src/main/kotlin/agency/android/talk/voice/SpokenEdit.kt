package agency.android.talk.voice

import agency.android.talk.text.isEcmaWhitespace

enum class VoiceLanguage { JAPANESE, ENGLISH }

data class SpokenEdit(val text: String, val cursor: Int)

/**
 * Inserts final words as plain text at a UTF-16 field cursor, matching the web's spokenInto.
 * Only English needs a joining space. Validation and submission remain the composer's work.
 * Interim guesses must not call this: they are displayed separately and never kept in a draft.
 */
fun spokenInto(text: String, cursor: Int, spoken: String, language: VoiceLanguage): SpokenEdit {
    val words = spoken.trim(::isEcmaWhitespace)
    val at = cursor.coerceIn(0, text.length)
    if (words.isEmpty()) return SpokenEdit(text, at)
    val before = text.substring(0, at)
    val gap = if (language == VoiceLanguage.ENGLISH && before.isNotEmpty() && !isEcmaWhitespace(before.last())) " " else ""
    val inserted = gap + words
    return SpokenEdit(before + inserted + text.substring(at), at + inserted.length)
}
