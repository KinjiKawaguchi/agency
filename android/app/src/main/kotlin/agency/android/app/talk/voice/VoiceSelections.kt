package agency.android.app.talk.voice

import agency.android.talk.voice.VoiceMode

import agency.android.talk.voice.VoiceLanguage

/** A person's choice is independent of which recognizers Android currently offers. */
internal data class VoiceSelection(val mode: VoiceMode = VoiceMode.LOCAL, val consented: Boolean = false)
internal data class VoiceSelections(
    val japanese: VoiceSelection = VoiceSelection(),
    val english: VoiceSelection = VoiceSelection(),
) {
    fun forLanguage(language: VoiceLanguage): VoiceSelection = when (language) {
        VoiceLanguage.JAPANESE -> japanese
        VoiceLanguage.ENGLISH -> english
    }
}
internal data class VoiceAvailability(val local: Boolean, val service: Boolean) {
    fun supports(mode: VoiceMode): Boolean = when (mode) {
        VoiceMode.LOCAL -> local
        VoiceMode.SERVICE -> service
    }
}
