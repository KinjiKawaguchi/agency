package agency.android.app.talk.voice

import agency.android.app.settings.voice.VoicePreferences
import agency.android.talk.composer.*
import agency.android.talk.voice.VoiceLanguage
import agency.android.talk.voice.VoiceMode
import agency.android.talk.voice.VoiceService
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

internal data class VoiceInputState(val settingsOpen: Boolean = false, val permissionRefused: Boolean = false)

/** The selected conversation's UI-dispatcher connection between recognition, choices and its field. */
internal class VoiceInput(factory: VoiceFactory, val field: MessageEditor, private val preferences: VoicePreferences,
    private val current: () -> MessageComposition, private val visible: () -> Boolean,
    private val permission: () -> Boolean, private val availability: () -> VoiceAvailability,
    private val uiLanguage: () -> String, private val onEdit: (String) -> Unit,
    private val service: () -> VoiceService? = { null },
) {
    private val mutable = MutableStateFlow(VoiceInputState())
    val state = mutable.asStateFlow()
    private var closed = false
    private var lease: MessageEditorLease? = null
    private val capture = VoiceCapture(factory, ::gate) { target, text ->
        val saved = lease
        lease = null
        if (saved != null) field.insert(saved, current(), text, target.language, onEdit)
    }
    val captureState = capture.state

    fun press(): VoicePress {
        if (closed) return VoicePress.STOPPED
        if (captureState.value.listening) { stop(); return VoicePress.STOPPED }
        if (permission()) mutable.value = mutable.value.copy(permissionRefused = false)
        lease = field.lease(current())
        val result = capture.press()
        if (result == VoicePress.SETTINGS || result == VoicePress.UNAVAILABLE)
            mutable.value = mutable.value.copy(settingsOpen = true)
        if (result != VoicePress.STARTED) lease = null
        return result
    }

    fun permissionResult(granted: Boolean) {
        if (!closed) mutable.value = mutable.value.copy(permissionRefused = !granted)
    }
    fun enabled(value: Boolean) = change { preferences.setEnabled(value) }
    fun language(value: VoiceLanguage) = change { preferences.setLanguage(value) }
    fun mode(value: VoiceMode) = change { preferences.setMode(preferences.state.value.spokenLanguage(uiLanguage()), value) }
    fun agree(value: VoiceLanguage, shownService: VoiceService?) = change {
        val named = shownService?.packageName
        if (named != null && named == service()?.packageName) preferences.agree(value, named)
    }
    fun dismissSettings() { mutable.value = mutable.value.copy(settingsOpen = false) }
    fun dismissNotice() { stop(); mutable.value = mutable.value.copy(permissionRefused = false) }
    fun reconcile() { capture.reconcile(); if (!captureState.value.listening) lease = null }
    fun stop() { lease = null; capture.stop() }
    fun close() { closed = true; lease = null; capture.close() }
    fun submit(send: () -> Unit) { stop(); if (!closed) send() }

    private fun change(write: () -> Unit) { stop(); if (!closed) write() }

    private fun gate(): VoiceGate {
        val composition = current()
        val choices = preferences.state.value
        val language = choices.spokenLanguage(uiLanguage())
        val servicePackage = service()?.packageName
        val live = if (!closed && visible()) field.lease(composition) else null
        val target = live?.let { VoiceTarget(composition.scope.home, composition.scope.account,
            composition.session, composition.scope.conversation, it.revision, it.cursor, language) }
        return VoiceGate(target, VoiceSelections(
            VoiceSelection(choices.mode(VoiceLanguage.JAPANESE), choices.consented(VoiceLanguage.JAPANESE, servicePackage)),
            VoiceSelection(choices.mode(VoiceLanguage.ENGLISH), choices.consented(VoiceLanguage.ENGLISH, servicePackage))),
            choices.enabled, availability(), permission(), servicePackage)
    }
}
