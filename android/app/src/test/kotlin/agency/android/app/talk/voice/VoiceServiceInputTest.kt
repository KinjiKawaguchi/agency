package agency.android.app.talk.voice

import agency.android.talk.voice.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class VoiceServiceInputTest {
    @Test fun `switching the default app requires agreement again and rejects the old result`() {
        val f = InputFixture()
        f.input.agree(VoiceLanguage.ENGLISH, f.service)
        assertEquals(VoicePress.STARTED, f.input.press())
        val old = f.sessions.single()
        f.service = VoiceService("example.other", "Same label")
        old.listener.onResults(answer("late"))
        assertTrue(f.writes.isEmpty())
        f.input.reconcile()
        assertEquals(VoicePress.SETTINGS, f.input.press())
        assertEquals(1, f.sessions.size)
        f.input.agree(VoiceLanguage.ENGLISH, f.service)
        assertEquals(VoicePress.STARTED, f.input.press())
        assertEquals(2, f.sessions.size)
    }

    @Test fun `Agree binds what was displayed rather than a service swapped before the press`() {
        val f = InputFixture(); val displayed = f.service
        f.service = VoiceService("example.other")
        f.input.agree(VoiceLanguage.ENGLISH, displayed)
        assertFalse(f.preferences.state.value.consented(VoiceLanguage.ENGLISH, displayed!!.packageName))
        assertEquals(VoicePress.SETTINGS, f.input.press())
        assertTrue(f.sessions.isEmpty())
        f.service = null
        f.input.agree(VoiceLanguage.ENGLISH, null)
        assertEquals(VoicePress.SETTINGS, f.input.press())
    }
}
