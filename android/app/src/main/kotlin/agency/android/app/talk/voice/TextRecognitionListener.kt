package agency.android.app.talk.voice

import android.os.Bundle
import android.speech.RecognitionListener

internal enum class VoiceFailure { MICROPHONE, NETWORK, LANGUAGE, FAILED }
internal sealed interface VoiceEvent {
    data object Ready : VoiceEvent
    data object QuietEnd : VoiceEvent
    data class Partial(val text: String) : VoiceEvent
    data class Final(val text: String) : VoiceEvent
    data class Failed(val problem: VoiceFailure) : VoiceEvent
}

/** The platform callback boundary exposes text and typed states, never audio or raw error data. */
internal class TextRecognitionListener(private val current: () -> Boolean,
    private val emit: (VoiceEvent) -> Unit,
) : RecognitionListener {
    override fun onReadyForSpeech(params: Bundle?) = Unit
    override fun onPartialResults(partialResults: Bundle?) = Unit
    override fun onResults(results: Bundle?) = Unit
    override fun onError(error: Int) = Unit
    override fun onBufferReceived(buffer: ByteArray?) = Unit
    override fun onBeginningOfSpeech() = Unit
    override fun onEndOfSpeech() = Unit
    override fun onRmsChanged(rmsdB: Float) = Unit
    override fun onEvent(eventType: Int, params: Bundle?) = Unit
}
