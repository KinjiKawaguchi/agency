package agency.android.app.talk.voice

import android.os.Bundle
import android.speech.SpeechRecognizer
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class TextRecognitionListenerTest {
    @Test fun `only the first text candidate and typed events cross the callback boundary`() {
        val events = mutableListOf<VoiceEvent>()
        val listener = TextRecognitionListener({ true }, events::add)
        listener.onReadyForSpeech(Bundle().apply { putString("untrusted", "not a notice") })
        listener.onPartialResults(answer("guess", "other guess"))
        listener.onResults(answer("final 日本語 😀", "other final"))
        listener.onResults(answer())
        listener.onResults(null)
        assertEquals(listOf(VoiceEvent.Ready, VoiceEvent.Partial("guess"), VoiceEvent.Final("final 日本語 😀"),
            VoiceEvent.QuietEnd, VoiceEvent.QuietEnd), events)
    }

    @Test fun `late callback data cannot cross an invalidated conversation or draft lease`() {
        var current = true
        val events = mutableListOf<VoiceEvent>()
        val listener = TextRecognitionListener({ current }, events::add)
        listener.onPartialResults(answer("current"))
        current = false
        listener.onReadyForSpeech(Bundle())
        listener.onPartialResults(answer("late partial"))
        listener.onResults(answer("late final"))
        for (error in -1..100) listener.onError(error)
        assertEquals(listOf(VoiceEvent.Partial("current")), events)
    }

    @Test fun `platform errors become fixed categories and no-match stays quiet`() {
        for (error in -1..100) {
            val events = mutableListOf<VoiceEvent>()
            TextRecognitionListener({ true }, events::add).onError(error)
            val expected = when (error) {
                SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> VoiceEvent.QuietEnd
                SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> VoiceEvent.Failed(VoiceFailure.MICROPHONE)
                SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> VoiceEvent.Failed(VoiceFailure.NETWORK)
                SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED, SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> VoiceEvent.Failed(VoiceFailure.LANGUAGE)
                else -> VoiceEvent.Failed(VoiceFailure.FAILED)
            }
            assertEquals("error $error", listOf(expected), events)
        }
    }

    @Test fun `malformed result values become a typed failure rather than an exception`() {
        val events = mutableListOf<VoiceEvent>()
        val listener = TextRecognitionListener({ true }, events::add)
        val wrong = Bundle().apply { putIntegerArrayList(SpeechRecognizer.RESULTS_RECOGNITION, arrayListOf(7)) }
        listener.onResults(wrong)
        listener.onPartialResults(wrong)
        assertEquals(List(2) { VoiceEvent.Failed(VoiceFailure.FAILED) }, events)
    }

    @Test fun `sound level event buffers and speech boundaries expose no payload`() {
        val events = mutableListOf<VoiceEvent>()
        val listener = TextRecognitionListener({ true }, events::add)
        listener.onRmsChanged(Float.NaN)
        listener.onBeginningOfSpeech()
        listener.onEndOfSpeech()
        listener.onEvent(11, answer("not recognized text"))
        listener.onPartialResults(null)
        listener.onBufferReceived(byteArrayOf(1, 2, 3))
        assertTrue(events.isEmpty())
    }
}

internal fun answer(vararg words: String) = Bundle().apply {
    putStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION, ArrayList(words.toList()))
}
