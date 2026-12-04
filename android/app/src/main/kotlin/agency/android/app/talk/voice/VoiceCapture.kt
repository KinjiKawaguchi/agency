package agency.android.app.talk.voice

import agency.android.client.talk.ConversationKey
import agency.android.talk.voice.VoiceLanguage
import android.speech.RecognitionListener
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

data class VoiceTarget(val home: String, val account: String, val session: String,
    val conversation: ConversationKey, val draftRevision: Long, val cursor: Int, val language: VoiceLanguage)
internal enum class VoiceMode { LOCAL, SERVICE }
internal data class VoiceGate(val target: VoiceTarget?, val mode: VoiceMode?, val enabled: Boolean,
    val consented: Boolean, val microphoneAllowed: Boolean)
internal enum class VoicePress { UNAVAILABLE, SETTINGS, PERMISSION, STARTED, STOPPED }
internal data class VoiceCaptureState(val listening: Boolean = false, val partial: String? = null,
    val failure: VoiceFailure? = null)
internal interface VoiceSession {
    fun start(language: VoiceLanguage, listener: RecognitionListener)
    fun close()
}
internal fun interface VoiceFactory { fun create(mode: VoiceMode): VoiceSession }

/** Calls, gate changes and recognition callbacks belong to one UI dispatcher. */
internal class VoiceCapture(private val factory: VoiceFactory, private val current: () -> VoiceGate,
    private val finalText: (VoiceTarget, String) -> Unit,
) {
    private val mutable = MutableStateFlow(VoiceCaptureState())
    val state: StateFlow<VoiceCaptureState> = mutable
    fun press(): VoicePress = VoicePress.STOPPED
    fun reconcile() = Unit
    fun stop() = Unit
    fun close() = Unit
}
