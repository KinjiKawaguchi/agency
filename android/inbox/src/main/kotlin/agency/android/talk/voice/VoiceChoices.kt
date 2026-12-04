package agency.android.talk.voice

/** App-wide preferences; consent is specific to a spoken language, never microphone permission. */
data class VoiceChoices(val enabled: Boolean = true, val language: VoiceLanguage? = null,
    val japaneseConsent: Boolean = false, val englishConsent: Boolean = false,
    val japaneseMode: VoiceMode = VoiceMode.LOCAL, val englishMode: VoiceMode = VoiceMode.LOCAL) {
    fun mode(language: VoiceLanguage): VoiceMode = VoiceMode.LOCAL
    fun choose(language: VoiceLanguage, mode: VoiceMode): VoiceChoices = this
    fun spokenLanguage(uiLanguage: String): VoiceLanguage = language ?:
        if (uiLanguage == "ja") VoiceLanguage.JAPANESE else VoiceLanguage.ENGLISH
    fun consented(language: VoiceLanguage): Boolean =
        if (language == VoiceLanguage.JAPANESE) japaneseConsent else englishConsent
    fun agree(language: VoiceLanguage): VoiceChoices =
        if (language == VoiceLanguage.JAPANESE) copy(japaneseConsent = true) else copy(englishConsent = true)
    fun encode(): String = "1${bit(enabled)}${when (language) {
        null -> '-'; VoiceLanguage.JAPANESE -> 'j'; VoiceLanguage.ENGLISH -> 'e'
    }}${bit(japaneseConsent)}${bit(englishConsent)}"

    companion object {
        /** Five ASCII characters: version, enabled, language, Japanese consent, English consent. */
        fun decode(raw: String?): VoiceChoices? {
            if (raw == null || !raw.matches(Regex("1[01][-je][01][01]"))) return null
            return VoiceChoices(raw[1] == '1', when (raw[2]) {
                'j' -> VoiceLanguage.JAPANESE; 'e' -> VoiceLanguage.ENGLISH; else -> null
            }, raw[3] == '1', raw[4] == '1')
        }
        private fun bit(value: Boolean) = if (value) '1' else '0'
    }
}
