package agency.android.app.settings.voice

import agency.android.talk.voice.VoiceChoices
import agency.android.talk.voice.VoiceLanguage
import agency.android.talk.voice.VoiceMode
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

internal interface VoiceChoiceStore {
    fun read(): String?
    fun write(value: String)
}

/** One owner per app process; changes and persistence are serialized by its caller. */
internal class VoicePreferences(private val store: VoiceChoiceStore) {
    private val mutable = MutableStateFlow(try { VoiceChoices.decode(store.read()) ?: VoiceChoices() }
        catch (_: Exception) { VoiceChoices() })
    val state: StateFlow<VoiceChoices> = mutable
    fun setEnabled(enabled: Boolean) = change(state.value.copy(enabled = enabled))
    fun setLanguage(language: VoiceLanguage) = change(state.value.copy(language = language))
    fun setMode(language: VoiceLanguage, mode: VoiceMode) = change(state.value.choose(language, mode))
    fun agree(language: VoiceLanguage, servicePackage: String) = change(state.value.agree(language, servicePackage))

    private fun change(next: VoiceChoices) {
        mutable.value = next
        try { store.write(next.encode()) } catch (_: Exception) { /* Choices survive in this owner only. */ }
    }
}
