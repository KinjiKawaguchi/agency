package agency.android.talk.voice

/** App-wide preferences; consent names a spoken language and a recognition app, never microphone permission. */
data class VoiceChoices(val enabled: Boolean = true, val language: VoiceLanguage? = null,
    val japaneseConsent: Boolean = false, val englishConsent: Boolean = false,
    val japaneseMode: VoiceMode = VoiceMode.LOCAL, val englishMode: VoiceMode = VoiceMode.LOCAL,
    val japaneseService: String? = null, val englishService: String? = null) {
    fun mode(language: VoiceLanguage): VoiceMode =
        if (language == VoiceLanguage.JAPANESE) japaneseMode else englishMode
    fun choose(language: VoiceLanguage, mode: VoiceMode): VoiceChoices =
        if (language == VoiceLanguage.JAPANESE) copy(japaneseMode = mode) else copy(englishMode = mode)
    fun spokenLanguage(uiLanguage: String): VoiceLanguage = language ?:
        if (uiLanguage == "ja") VoiceLanguage.JAPANESE else VoiceLanguage.ENGLISH
    fun consented(language: VoiceLanguage, servicePackage: String?): Boolean = servicePackage != null &&
        if (language == VoiceLanguage.JAPANESE) japaneseConsent && japaneseService == servicePackage
        else englishConsent && englishService == servicePackage
    fun agree(language: VoiceLanguage, servicePackage: String): VoiceChoices {
        require(VoiceService.validPackage(servicePackage))
        return if (language == VoiceLanguage.JAPANESE) copy(japaneseConsent = true, japaneseService = servicePackage)
        else copy(englishConsent = true, englishService = servicePackage)
    }
    fun encode(): String {
        val fields = "${bit(enabled)}${when (language) {
            null -> '-'; VoiceLanguage.JAPANESE -> 'j'; VoiceLanguage.ENGLISH -> 'e'
        }}${bit(japaneseConsent)}${bit(englishConsent)}"
        if (japaneseService != null || englishService != null)
            return "3$fields${bit(japaneseMode == VoiceMode.SERVICE)}${bit(englishMode == VoiceMode.SERVICE)}|${japaneseService.orEmpty()}|${englishService.orEmpty()}"
        return if (japaneseMode == VoiceMode.LOCAL && englishMode == VoiceMode.LOCAL) "1$fields"
        else "2$fields${bit(japaneseMode == VoiceMode.SERVICE)}${bit(englishMode == VoiceMode.SERVICE)}"
    }

    companion object {
        /** Unbound legacy consent bits are kept as data but cannot authorize a service. */
        fun decode(raw: String?): VoiceChoices? {
            if (raw == null || raw.length > MAX_BYTES) return null
            if (raw.startsWith("3")) return decodeBound(raw)
            if (!raw.matches(Regex("(?:1[01][-je][01][01]|2[01][-je][01][01][01][01])"))) return null
            return VoiceChoices(raw[1] == '1', when (raw[2]) {
                'j' -> VoiceLanguage.JAPANESE; 'e' -> VoiceLanguage.ENGLISH; else -> null
            }, raw[3] == '1', raw[4] == '1',
                if (raw.getOrNull(5) == '1') VoiceMode.SERVICE else VoiceMode.LOCAL,
                if (raw.getOrNull(6) == '1') VoiceMode.SERVICE else VoiceMode.LOCAL)
        }
        const val MAX_BYTES = 519
        private fun decodeBound(raw: String): VoiceChoices? {
            val parts = raw.split('|')
            if (parts.size != 3 || !parts[0].matches(Regex("3[01][-je][01][01][01][01]"))) return null
            val packages = parts.drop(1).map { it.takeIf(String::isNotEmpty) }
            if (packages.any { it != null && !VoiceService.validPackage(it) }) return null
            val base = decode("2" + parts[0].drop(1)) ?: return null
            if ((packages[0] != null && !base.japaneseConsent) || (packages[1] != null && !base.englishConsent)) return null
            return base.copy(japaneseService = packages[0], englishService = packages[1])
        }
        private fun bit(value: Boolean) = if (value) '1' else '0'
    }
}
