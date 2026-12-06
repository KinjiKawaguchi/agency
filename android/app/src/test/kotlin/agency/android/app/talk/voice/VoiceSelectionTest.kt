package agency.android.app.talk.voice

import agency.android.talk.voice.VoiceMode

import agency.android.talk.voice.VoiceLanguage
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria: availability cannot choose a mode or lend another language's consent. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class VoiceSelectionTest {
    @Test fun `each service language requires its own consent even when the other was agreed`() {
        for (language in VoiceLanguage.entries) for (japanese in listOf(false, true))
            for (english in listOf(false, true)) {
                val choices = VoiceSelections(VoiceSelection(VoiceMode.SERVICE, japanese),
                    VoiceSelection(VoiceMode.SERVICE, english))
                val gate = readyGate().let { it.copy(target = it.target!!.copy(language = language), selections = choices) }
                val f = CaptureFixture(gate)
                val agreed = if (language == VoiceLanguage.JAPANESE) japanese else english
                assertEquals("$language ja=$japanese en=$english",
                    if (agreed) VoicePress.STARTED else VoicePress.SETTINGS, f.capture.press())
                assertEquals(if (agreed) listOf(VoiceMode.SERVICE) else emptyList<VoiceMode>(), f.modes)
            }
    }

    @Test fun `chosen mode never changes with availability or the other language choice`() {
        for (language in VoiceLanguage.entries) for (mode in VoiceMode.entries)
            for (local in listOf(false, true)) for (service in listOf(false, true)) {
                val choice = VoiceSelection(mode, true)
                val other = VoiceSelection(if (mode == VoiceMode.LOCAL) VoiceMode.SERVICE else VoiceMode.LOCAL, true)
                val choices = if (language == VoiceLanguage.JAPANESE) VoiceSelections(choice, other)
                    else VoiceSelections(other, choice)
                val gate = readyGate().let { it.copy(target = it.target!!.copy(language = language),
                    selections = choices, availability = VoiceAvailability(local, service)) }
                val f = CaptureFixture(gate)
                val offered = if (mode == VoiceMode.LOCAL) local else service
                assertEquals(if (offered) VoicePress.STARTED else VoicePress.UNAVAILABLE, f.capture.press())
                assertEquals(if (offered) listOf(mode) else emptyList<VoiceMode>(), f.modes)
                assertTrue(f.finals.isEmpty())
            }
    }

    @Test fun `defaults never authorize a service in either language`() {
        for (language in VoiceLanguage.entries) {
            val choices = VoiceSelections()
            assertEquals(VoiceSelection(VoiceMode.LOCAL, false), choices.forLanguage(language))
            val gate = readyGate().let { it.copy(target = it.target!!.copy(language = language),
                selections = choices, availability = VoiceAvailability(false, true)) }
            val f = CaptureFixture(gate)
            assertEquals(VoicePress.UNAVAILABLE, f.capture.press())
            assertTrue(f.sessions.isEmpty())
        }
    }
}
