package agency.android.talk.voice

/** App-wide preferences; consent is specific to a spoken language, never microphone permission. */
data class VoiceChoices(val enabled: Boolean = true, val language: VoiceLanguage? = null,
    val japaneseConsent: Boolean = false, val englishConsent: Boolean = false) {
    fun spokenLanguage(uiLanguage: String): VoiceLanguage = language ?: VoiceLanguage.ENGLISH
    fun consented(language: VoiceLanguage): Boolean = false
    fun agree(language: VoiceLanguage): VoiceChoices = this
    fun encode(): String = ""
    companion object { fun decode(raw: String?): VoiceChoices? = null }
}
