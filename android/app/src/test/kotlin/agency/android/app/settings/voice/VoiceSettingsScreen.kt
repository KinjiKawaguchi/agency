package agency.android.app.settings.voice

import agency.android.settings.*
import agency.android.talk.voice.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration

/** The settings screen with the voice row alone, as the host lists it. */
@Composable
internal fun VoiceSettingsScreen(preferences: VoicePreferences, availability: VoiceAvailability, service: VoiceService?,
    enabled: Boolean, currentService: () -> VoiceService?) {
    val words = SettingsWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val row = voiceSettingsRow(preferences, availability, service, enabled, currentService)
    SettingsScreen(listOf(SettingsSection(SettingsGroup.INPUT, listOf(row))), words, enabled)
}
