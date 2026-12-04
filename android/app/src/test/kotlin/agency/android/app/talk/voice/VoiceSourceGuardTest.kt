package agency.android.app.talk.voice

import java.io.File
import org.junit.Assert.*
import org.junit.Test

/** A backstop for the behavioural sentinel-buffer test, not a substitute for it. */
class VoiceSourceGuardTest {
    @Test fun `voice callbacks neither record nor write audio and the buffer body ignores its argument`() {
        val root = File(requireNotNull(System.getProperty("agency.fixtures"))).parentFile
        val voice = File(root, "android/app/src/main/kotlin/agency/android/app/talk/voice")
        val files = voice.walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()
        assertTrue(files.isNotEmpty())
        val forbidden = listOf("AudioRecord", "MediaRecorder", "java.io.", "java.nio.file.",
            "android.database.", "android.util.Log", "androidx.room.")
        for (file in files) {
            val source = file.readText()
            for (name in forbidden) assertFalse("${file.name} names $name", source.contains(name))
        }
        val listener = File(voice, "TextRecognitionListener.kt").readLines()
        assertEquals(listOf("override fun onBufferReceived(buffer: ByteArray?) = Unit"),
            listener.filter { it.contains("fun onBufferReceived") }.map { it.trim() })
    }
}
