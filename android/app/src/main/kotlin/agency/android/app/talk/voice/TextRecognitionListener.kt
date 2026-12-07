package agency.android.app.talk.voice

import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.SpeechRecognizer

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
    override fun onReadyForSpeech(params: Bundle?) = deliver { VoiceEvent.Ready }
    override fun onPartialResults(partialResults: Bundle?) = result(partialResults, final = false)
    override fun onResults(results: Bundle?) = result(results, final = true)
    override fun onError(error: Int) = deliver {
        when (error) {
            SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> VoiceEvent.QuietEnd
            SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> VoiceEvent.Failed(VoiceFailure.MICROPHONE)
            SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> VoiceEvent.Failed(VoiceFailure.NETWORK)
            SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED, SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> VoiceEvent.Failed(VoiceFailure.LANGUAGE)
            else -> VoiceEvent.Failed(VoiceFailure.FAILED)
        }
    }
    // Recognition services may deliver audio here. Do not examine, retain, log or forward it.
    override fun onBufferReceived(buffer: ByteArray?) = Unit
    override fun onBeginningOfSpeech() = Unit
    override fun onEndOfSpeech() = Unit
    override fun onRmsChanged(rmsdB: Float) = Unit
    override fun onEvent(eventType: Int, params: Bundle?) = Unit

    private fun result(bundle: Bundle?, final: Boolean) = deliver {
        try {
            val words = bundle?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()
            when {
                words != null -> if (final) VoiceEvent.Final(words) else VoiceEvent.Partial(words)
                final -> VoiceEvent.QuietEnd
                else -> null
            }
        } catch (_: RuntimeException) { VoiceEvent.Failed(VoiceFailure.FAILED) }
    }

    private fun deliver(event: () -> VoiceEvent?) {
        if (current()) event()?.let(emit)
    }
}
