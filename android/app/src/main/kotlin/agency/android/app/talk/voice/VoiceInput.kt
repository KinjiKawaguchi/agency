package agency.android.app.talk.voice

import agency.android.app.settings.voice.VoicePreferences
import agency.android.talk.composer.*
import agency.android.talk.voice.VoiceLanguage
import agency.android.talk.voice.VoiceMode
import kotlinx.coroutines.flow.MutableStateFlow

internal data class VoiceInputState(val settingsOpen: Boolean = false, val permissionRefused: Boolean = false)

/** The selected conversation's UI-dispatcher connection between recognition, choices and its field. */
internal class VoiceInput(factory: VoiceFactory, val field: MessageEditor, private val preferences: VoicePreferences,
    private val current: () -> MessageComposition, private val visible: () -> Boolean,
    private val permission: () -> Boolean, private val availability: () -> VoiceAvailability,
    private val uiLanguage: () -> String, private val onEdit: (String) -> Unit,
) {
    val state = MutableStateFlow(VoiceInputState())
    val captureState = MutableStateFlow(VoiceCaptureState())
    fun press(): VoicePress = VoicePress.STOPPED
    fun permissionResult(granted: Boolean) = Unit
    fun enabled(value: Boolean) = Unit
    fun language(value: VoiceLanguage) = Unit
    fun mode(value: VoiceMode) = Unit
    fun agree(value: VoiceLanguage) = Unit
    fun dismissSettings() = Unit
    fun dismissNotice() = Unit
    fun reconcile() = Unit
    fun stop() = Unit
    fun close() = Unit
    fun submit(send: () -> Unit) = Unit
}
