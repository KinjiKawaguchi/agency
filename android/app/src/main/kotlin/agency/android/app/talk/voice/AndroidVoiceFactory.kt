package agency.android.app.talk.voice

import agency.android.talk.voice.VoiceMode

import agency.android.talk.voice.VoiceLanguage
import android.content.Context
import android.content.Intent
import android.content.ComponentName
import agency.android.app.settings.voice.DefaultVoiceService
import agency.android.talk.voice.VoiceService
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

/** Explicit local recognition is a distinct service; its failure must never select a generic one. */
internal class AndroidVoiceFactory(private val context: Context,
    private val createService: (ComponentName) -> SpeechRecognizer = { SpeechRecognizer.createSpeechRecognizer(context, it) },
) : VoiceFactory {
    private val defaultService = DefaultVoiceService(context)
    fun available() = VoiceAvailability(
        local = offered { SpeechRecognizer.isOnDeviceRecognitionAvailable(context) },
        service = service() != null && offered { SpeechRecognizer.isRecognitionAvailable(context) },
    )

    fun observeService(changed: () -> Unit): () -> Unit = defaultService.observe(changed)
    fun service(): VoiceService? = defaultService.read()
    private fun offered(check: () -> Boolean): Boolean = try { check() } catch (_: RuntimeException) { false }

    override fun create(mode: VoiceMode): VoiceSession = create(mode, service()?.packageName)
    override fun create(mode: VoiceMode, servicePackage: String?): VoiceSession {
        val recognizer = when (mode) {
            VoiceMode.LOCAL -> SpeechRecognizer.createOnDeviceSpeechRecognizer(context)
            VoiceMode.SERVICE -> {
                val component = requireNotNull(defaultService.component())
                check(servicePackage != null && component.packageName == servicePackage)
                createService(component)
            }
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
