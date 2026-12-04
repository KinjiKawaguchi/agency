package agency.android.app.talk.voice

import agency.android.talk.voice.VoiceLanguage
import android.content.Context
import android.content.Intent
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

/** Explicit local recognition is a distinct service; its failure must never select a generic one. */
internal class AndroidVoiceFactory(private val context: Context) : VoiceFactory {
    fun available(): VoiceAvailability = try {
        when {
            SpeechRecognizer.isOnDeviceRecognitionAvailable(context) -> VoiceAvailability(true, false)
            SpeechRecognizer.isRecognitionAvailable(context) -> VoiceAvailability(false, true)
            else -> VoiceAvailability(false, false)
        }
    } catch (_: RuntimeException) { VoiceAvailability(false, false) }

    override fun create(mode: VoiceMode): VoiceSession {
        val recognizer = when (mode) {
            VoiceMode.LOCAL -> SpeechRecognizer.createOnDeviceSpeechRecognizer(context)
            VoiceMode.SERVICE -> SpeechRecognizer.createSpeechRecognizer(context)
        }
        return AndroidVoiceSession(recognizer, mode)
    }
}

private class AndroidVoiceSession(private val recognizer: SpeechRecognizer, private val mode: VoiceMode) : VoiceSession {
    private var closed = false
    override fun start(language: VoiceLanguage, listener: RecognitionListener) {
        check(!closed)
        recognizer.setRecognitionListener(listener)
        recognizer.startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, if (language == VoiceLanguage.JAPANESE) "ja-JP" else "en-US")
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
            putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, mode == VoiceMode.LOCAL)
        })
    }
    override fun close() {
        if (closed) return
        closed = true
        try { recognizer.cancel() } finally { recognizer.destroy() }
    }
}
