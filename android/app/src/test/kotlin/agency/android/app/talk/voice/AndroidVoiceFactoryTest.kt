package agency.android.app.talk.voice

import agency.android.talk.voice.VoiceMode

import agency.android.talk.voice.VoiceLanguage
import android.content.Intent
import android.provider.Settings
import android.content.pm.ResolveInfo
import android.content.pm.ServiceInfo
import android.speech.RecognitionService
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import java.io.File
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowSpeechRecognizer

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class AndroidVoiceFactoryTest {
    private val app get() = RuntimeEnvironment.getApplication()

    @Test fun `discovery reports independent capabilities and does not create a recognizer`() {
        val factory = AndroidVoiceFactory(app)
        ShadowSpeechRecognizer.setIsOnDeviceRecognitionAvailable(false)
        assertEquals(VoiceAvailability(false, false), factory.available())
        Settings.Secure.putString(app.contentResolver, "voice_recognition_service", "example.test/Speech")
        shadowOf(app.packageManager).addResolveInfoForIntent(Intent(RecognitionService.SERVICE_INTERFACE),
            ResolveInfo().apply { serviceInfo = ServiceInfo().apply { packageName = "example.test"; name = "Speech" } })
        assertEquals(VoiceAvailability(false, true), factory.available())
        ShadowSpeechRecognizer.setIsOnDeviceRecognitionAvailable(true)
        assertEquals(VoiceAvailability(true, true), factory.available())
        assertNull(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
    }

    @Test fun `local creation failure never creates a generic recognizer`() {
        ShadowSpeechRecognizer.setIsOnDeviceRecognitionAvailable(false)
        assertThrows(UnsupportedOperationException::class.java) { AndroidVoiceFactory(app).create(VoiceMode.LOCAL) }
        assertNull(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
    }

    @Test fun `both languages request text only and cleanup destroys the recognizer`() {
        for (mode in VoiceMode.entries) for (language in VoiceLanguage.entries) {
            ShadowSpeechRecognizer.setIsOnDeviceRecognitionAvailable(true)
            Settings.Secure.putString(app.contentResolver, "voice_recognition_service", "example.test/Speech")
            val session = AndroidVoiceFactory(app).create(mode)
            val events = mutableListOf<VoiceEvent>()
            session.start(language, TextRecognitionListener({ true }, events::add))
            shadowOf(android.os.Looper.getMainLooper()).idle()
            val native = shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer())
            val intent = native.lastRecognizerIntent
            assertEquals(RecognizerIntent.ACTION_RECOGNIZE_SPEECH, intent.action)
            assertEquals(if (language == VoiceLanguage.JAPANESE) "ja-JP" else "en-US",
                intent.getStringExtra(RecognizerIntent.EXTRA_LANGUAGE))
            assertEquals(RecognizerIntent.LANGUAGE_MODEL_FREE_FORM, intent.getStringExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL))
            assertTrue(intent.getBooleanExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, false))
            assertEquals(1, intent.getIntExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 0))
            assertEquals(mode == VoiceMode.LOCAL, intent.getBooleanExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, false))
            assertEquals(setOf(RecognizerIntent.EXTRA_LANGUAGE, RecognizerIntent.EXTRA_LANGUAGE_MODEL,
                RecognizerIntent.EXTRA_PARTIAL_RESULTS, RecognizerIntent.EXTRA_MAX_RESULTS, RecognizerIntent.EXTRA_PREFER_OFFLINE),
                intent.extras!!.keySet())
            native.triggerOnResults(answer("text"))
            assertEquals(listOf(VoiceEvent.Final("text")), events)
            session.close(); session.close()
            assertTrue(native.isDestroyed)
        }
    }

    @Test fun `manifest asks only for recording permission among audio permissions and queries recognition services`() {
        val root = File(requireNotNull(System.getProperty("agency.fixtures"))).parentFile
        val doc = javax.xml.parsers.DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
            .newDocumentBuilder().parse(File(root, "android/app/src/main/AndroidManifest.xml"))
        val ns = "http://schemas.android.com/apk/res/android"
        val permissions = doc.getElementsByTagName("uses-permission").let { nodes ->
            (0 until nodes.length).map { (nodes.item(it) as org.w3c.dom.Element).getAttributeNS(ns, "name") }
        }
        assertEquals(listOf("android.permission.RECORD_AUDIO"), permissions.filter { "AUDIO" in it || "RECORD" in it })
        val queries = doc.getElementsByTagName("queries")
        assertEquals(1, queries.length)
        val actions = (queries.item(0) as org.w3c.dom.Element).getElementsByTagName("action")
        assertTrue((0 until actions.length).any {
            (actions.item(it) as org.w3c.dom.Element).getAttributeNS(ns, "name") == RecognitionService.SERVICE_INTERFACE
        })
    }
}
