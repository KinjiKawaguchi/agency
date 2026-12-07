package agency.android.app.settings.voice

import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import agency.android.talk.voice.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class VoiceSettingsDestinationTest {
    @get:Rule val compose = createComposeRule()
    private var saved: String? = null
    private val preferences = VoicePreferences(object : VoiceChoiceStore {
        override fun read() = saved
        override fun write(value: String) { saved = value }
    })
    private val words = TalkWords.forLanguage("en")
    @Test fun changesReachTheSharedPreferenceOwnerAndConsentRequiresTheCurrentService() {
        val shown = VoiceService("example.speech")
        var actual: VoiceService? = shown
        compose.setContent { InboxTheme { VoiceSettingsDestination(preferences, VoiceAvailability.BOTH, shown, true) { actual } } }
        compose.onNodeWithText(words.text("voice.use")).performClick()
        compose.onNodeWithText(words.text("voice.service")).performScrollTo().performClick()
        compose.runOnIdle { actual = VoiceService("example.other") }
        compose.onNodeWithText(words.text("voice.agree")).performScrollTo().performClick()
        compose.runOnIdle { assertFalse(preferences.state.value.consented(VoiceLanguage.ENGLISH, shown.packageName)); actual = shown }
        compose.onNodeWithText(words.text("voice.agree")).performClick()
        compose.runOnIdle { assertTrue(preferences.state.value.consented(VoiceLanguage.ENGLISH, shown.packageName)) }
        compose.onNodeWithText("日本語").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(VoiceLanguage.JAPANESE, preferences.state.value.language) }
        compose.onNodeWithTag("voice-enabled").performScrollTo().performClick()
        compose.runOnIdle { assertFalse(preferences.state.value.enabled); assertEquals(preferences.state.value, VoiceChoices.decode(saved)) }
        compose.onNodeWithContentDescription("Close").performClick()
        compose.onNodeWithTag("voice-enabled").assertDoesNotExist()
    }
    @Test fun aDisconnectConfirmationCannotChangeVoiceChoices() {
        compose.setContent { InboxTheme { VoiceSettingsDestination(preferences, VoiceAvailability.BOTH, null, false) { null } } }
        compose.onNodeWithText(words.text("voice.use")).assertIsNotEnabled().performClick()
        compose.onNodeWithTag("voice-enabled").assertDoesNotExist()
        assertNull(saved)
    }
}
