package agency.android.app.talk.voice

import agency.android.talk.voice.VoiceMode
import android.content.ComponentName
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.provider.Settings
import android.speech.SpeechRecognizer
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
class AndroidVoiceServiceTest {
    private val app get() = RuntimeEnvironment.getApplication()
    private fun select(component: String?) = Settings.Secure.putString(app.contentResolver, "voice_recognition_service", component)

    @Test fun `the default component gives the app identity and an optional application label`() {
        val factory = AndroidVoiceFactory(app)
        assertNull(factory.service())
        select("example.speech/.Recognizer")
        assertEquals("example.speech", factory.service()!!.packageName)
        assertNull(factory.service()!!.label)
        shadowOf(app.packageManager).installPackage(PackageInfo().apply {
            packageName = "example.speech"
            applicationInfo = ApplicationInfo().apply { packageName = "example.speech"; nonLocalizedLabel = "Example Speech" }
        })
        assertEquals("Example Speech", factory.service()!!.label)
        shadowOf(app.packageManager).installPackage(PackageInfo().apply {
            packageName = "example.blank"
            applicationInfo = ApplicationInfo().apply { packageName = "example.blank" }
        })
        select("example.blank/.Recognizer")
        assertNull(factory.service()!!.label)
        select("malformed")
        assertNull(factory.service())
    }

    @Test fun `creation pins the consented app even if the default changes during the platform call`() {
        select("example.first/.Recognizer")
        var created: ComponentName? = null
        val factory = AndroidVoiceFactory(app) { component ->
            created = component
            select("example.other/.Recognizer")
            SpeechRecognizer.createSpeechRecognizer(app, component)
        }
        val session = factory.create(VoiceMode.SERVICE, "example.first")
        assertEquals(ComponentName("example.first", "example.first.Recognizer"), created)
        session.close()
        assertThrows(IllegalStateException::class.java) { factory.create(VoiceMode.SERVICE, "example.first") }
        assertThrows(IllegalStateException::class.java) { factory.create(VoiceMode.SERVICE, null) }
        assertTrue(shadowOf(ShadowSpeechRecognizer.getLatestSpeechRecognizer()).isDestroyed)
    }

    @Test fun `the real adapter supplies an explicit component to Android`() {
        select("example.first/.Recognizer")
        val session = AndroidVoiceFactory(app).create(VoiceMode.SERVICE, "example.first")
        val recognizer = ShadowSpeechRecognizer.getLatestSpeechRecognizer()
        val delegate = org.robolectric.util.ReflectionHelpers.getField<Any>(recognizer, "mDelegate")
        val component = org.robolectric.util.ReflectionHelpers.getField<ComponentName>(delegate, "mServiceComponent")
        assertEquals(ComponentName("example.first", "example.first.Recognizer"), component)
        session.close()
    }

    @Test fun `default changes notify while subscribed and stop notifying on disposal`() {
        val factory = AndroidVoiceFactory(app)
        var notices = 0
        val stop = factory.observeService { notices++ }
        select("example.first/.Recognizer")
        shadowOf(android.os.Looper.getMainLooper()).idle()
        assertTrue(notices > 0)
        stop(); val before = notices
        select("example.other/.Recognizer")
        shadowOf(android.os.Looper.getMainLooper()).idle()
        assertEquals(before, notices)
    }
}
