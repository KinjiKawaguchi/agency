package agency.android.app.settings

import agency.android.app.settings.voice.hostVoiceRow
import agency.android.settings.SettingsGroup
import agency.android.settings.SettingsScreen
import agency.android.settings.SettingsSection
import agency.android.settings.SettingsWords
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration

/** The settings tab: each group lists the rows the app has built for it, here the voice row alone. */
@Composable
internal fun HostSettings(enabled: Boolean) {
    val words = SettingsWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val sections = listOf(SettingsSection(SettingsGroup.INPUT, listOf(hostVoiceRow(enabled))))
    SettingsScreen(sections, words, enabled)
}
