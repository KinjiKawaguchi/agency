package agency.android.app.settings.voice

import agency.android.talk.voice.VoiceChoices
import agency.android.talk.voice.VoiceLanguage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

internal interface VoiceChoiceStore {
    fun read(): String?
    fun write(value: String)
}

/** One owner per app process; changes and persistence are serialized by its caller. */
internal class VoicePreferences(private val store: VoiceChoiceStore) {
    private val mutable = MutableStateFlow(VoiceChoices())
    val state: StateFlow<VoiceChoices> = mutable
    fun setEnabled(enabled: Boolean) = Unit
    fun setLanguage(language: VoiceLanguage) = Unit
    fun agree(language: VoiceLanguage) = Unit
}
