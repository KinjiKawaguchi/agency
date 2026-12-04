package agency.android.talk.voice

/** App-wide preferences; consent is specific to a spoken language, never microphone permission. */
data class VoiceChoices(val enabled: Boolean = true, val language: VoiceLanguage? = null,
    val japaneseConsent: Boolean = false, val englishConsent: Boolean = false,
    val japaneseMode: VoiceMode = VoiceMode.LOCAL, val englishMode: VoiceMode = VoiceMode.LOCAL) {
    fun mode(language: VoiceLanguage): VoiceMode =
        if (language == VoiceLanguage.JAPANESE) japaneseMode else englishMode
    fun choose(language: VoiceLanguage, mode: VoiceMode): VoiceChoices =
        if (language == VoiceLanguage.JAPANESE) copy(japaneseMode = mode) else copy(englishMode = mode)
    fun spokenLanguage(uiLanguage: String): VoiceLanguage = language ?:
        if (uiLanguage == "ja") VoiceLanguage.JAPANESE else VoiceLanguage.ENGLISH
    fun consented(language: VoiceLanguage): Boolean =
        if (language == VoiceLanguage.JAPANESE) japaneseConsent else englishConsent
    fun agree(language: VoiceLanguage): VoiceChoices =
        if (language == VoiceLanguage.JAPANESE) copy(japaneseConsent = true) else copy(englishConsent = true)
    fun consented(language: VoiceLanguage, servicePackage: String?): Boolean = consented(language)
    fun agree(language: VoiceLanguage, servicePackage: String): VoiceChoices = agree(language)
    fun encode(): String {
        val fields = "${bit(enabled)}${when (language) {
            null -> '-'; VoiceLanguage.JAPANESE -> 'j'; VoiceLanguage.ENGLISH -> 'e'
        }}${bit(japaneseConsent)}${bit(englishConsent)}"
        return if (japaneseMode == VoiceMode.LOCAL && englishMode == VoiceMode.LOCAL) "1$fields"
        else "2$fields${bit(japaneseMode == VoiceMode.SERVICE)}${bit(englishMode == VoiceMode.SERVICE)}"
    }

    companion object {
        /** Version 1 has local defaults; version 2 appends Japanese and English service-choice bits. */
        fun decode(raw: String?): VoiceChoices? {
            if (raw == null || !raw.matches(Regex("(?:1[01][-je][01][01]|2[01][-je][01][01][01][01])"))) return null
            return VoiceChoices(raw[1] == '1', when (raw[2]) {
                'j' -> VoiceLanguage.JAPANESE; 'e' -> VoiceLanguage.ENGLISH; else -> null
            }, raw[3] == '1', raw[4] == '1',
                if (raw.getOrNull(5) == '1') VoiceMode.SERVICE else VoiceMode.LOCAL,
                if (raw.getOrNull(6) == '1') VoiceMode.SERVICE else VoiceMode.LOCAL)
        }
        private fun bit(value: Boolean) = if (value) '1' else '0'
    }
}
