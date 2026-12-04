package agency.android.talk.voice

enum class VoiceLanguage { JAPANESE, ENGLISH }

data class SpokenEdit(val text: String, val cursor: Int)

/** Final recognizer words become editable text, never a submission. */
fun spokenInto(text: String, cursor: Int, spoken: String, language: VoiceLanguage): SpokenEdit =
    SpokenEdit(text, cursor.coerceIn(0, text.length))
