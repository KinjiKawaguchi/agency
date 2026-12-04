package agency.android.app.talk.voice

import agency.android.client.talk.ConversationKey
import agency.android.talk.voice.VoiceLanguage
import android.speech.RecognitionListener
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

internal data class VoiceTarget(val home: String, val account: String, val session: String,
    val conversation: ConversationKey, val draftRevision: Long, val cursor: Int, val language: VoiceLanguage)
internal enum class VoiceMode { LOCAL, SERVICE }
internal data class VoiceGate(val target: VoiceTarget?, val selections: VoiceSelections, val enabled: Boolean,
    val availability: VoiceAvailability, val microphoneAllowed: Boolean) {
    val mode: VoiceMode? get() = target?.language?.let { selections.forLanguage(it).mode }
    val consented: Boolean get() = selections.english.consented
}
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
    private data class Active(val token: Any, val gate: VoiceGate, val session: VoiceSession?)
    private var active: Active? = null
    private var boundary: Any = Any()
    private var closed = false
    private var observed = current()

    fun press(): VoicePress {
        if (closed) return VoicePress.STOPPED
        if (active != null) { stop(); return VoicePress.STOPPED }
        val gate = current()
        observed = gate
        if (gate.target == null || gate.mode == null) return VoicePress.UNAVAILABLE
        if (!gate.enabled || (gate.mode == VoiceMode.SERVICE && !gate.consented)) return VoicePress.SETTINGS
        if (!gate.microphoneAllowed) return VoicePress.PERMISSION
        return start(gate)
    }

    fun reconcile() {
        val gate = current()
        if (gate != observed) { observed = gate; stop() }
    }
    fun stop() { retire() }
    fun close() { closed = true; stop() }

    private fun start(gate: VoiceGate): VoicePress {
        val token = Any()
        boundary = token
        active = Active(token, gate, null)
        mutable.value = VoiceCaptureState(listening = true)
        try {
            val session = factory.create(requireNotNull(gate.mode))
            if (!valid(token, gate)) {
                if (active?.token === token) retire()
                release(session)
                return VoicePress.STOPPED
            }
            active = Active(token, gate, session)
            session.start(requireNotNull(gate.target).language,
                TextRecognitionListener({ valid(token, gate) }) { receive(gate, it) })
            return VoicePress.STARTED
        } catch (error: RuntimeException) {
            val live = valid(token, gate)
            if (active?.token === token) {
                val ended = retire()
                if (live && boundary === ended && stillCurrent(gate)) mutable.value = VoiceCaptureState(
                    failure = if (error is SecurityException) VoiceFailure.MICROPHONE else VoiceFailure.FAILED)
            }
            return VoicePress.STOPPED
        }
    }

    private fun valid(token: Any, gate: VoiceGate) = active?.token === token && stillCurrent(gate)
    private fun stillCurrent(gate: VoiceGate) = !closed && gate == current()

    /** TextRecognitionListener checks this capture's identity before delivering each event. */
    private fun receive(gate: VoiceGate, event: VoiceEvent) {
        when (event) {
            VoiceEvent.Ready -> Unit
            is VoiceEvent.Partial -> mutable.value = mutable.value.copy(partial = event.text)
            else -> {
                val ended = retire()
                if (boundary !== ended || !stillCurrent(gate)) return
                when (event) {
                    is VoiceEvent.Final -> finalText(requireNotNull(gate.target), event.text)
                    is VoiceEvent.Failed -> mutable.value = VoiceCaptureState(failure = event.problem)
                    else -> Unit
                }
            }
        }
    }

    /** Invalidate before platform cleanup, which may synchronously call back into the listener. */
    private fun retire(): Any {
        val ended = Any()
        val session = active?.session
        boundary = ended
        active = null
        mutable.value = VoiceCaptureState()
        session?.let(::release)
        return ended
    }
    private fun release(session: VoiceSession) {
        try { session.close() } catch (_: RuntimeException) { /* The lease is already invalid. */ }
    }
}
