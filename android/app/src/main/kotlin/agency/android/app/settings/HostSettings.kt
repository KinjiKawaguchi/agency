package agency.android.app.settings

import agency.android.app.desk.HostState
import agency.android.app.settings.history.hostHistory
import agency.android.app.settings.history.historySettingsRow
import agency.android.settings.history.HistoryState
import agency.android.app.settings.members.hostMembers
import agency.android.app.settings.members.membersSettingsRow
import agency.android.app.settings.node.nodeSettingsRow
import agency.android.settings.members.MembersState
import agency.android.app.settings.voice.hostVoiceRow
import agency.android.settings.SettingsGroup
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsScreen
import agency.android.settings.SettingsSection
import agency.android.settings.SettingsWords
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration

/** The settings tab: each group lists the rows the app has built for it. */
@Composable
internal fun HostSettings(enabled: Boolean, state: HostState) {
    val words = SettingsWords.forLanguage(LocalConfiguration.current.locales[0].language)
    SettingsScreen(settingsSections(state, words, hostVoiceRow(enabled), hostMembers(state), hostHistory(state)), words, enabled)
}

/** The groups in the order the list draws them, and the rows each has: the node's for a member whose node can say its version, the owner's people, the voice row. */
internal fun settingsSections(state: HostState, words: SettingsWords, voice: SettingsRow, members: MembersState?, history: HistoryState?): List<SettingsSection> = listOf(
    SettingsSection(SettingsGroup.CONNECTIONS, listOfNotNull(nodeSettingsRow(state, words))),
    SettingsSection(SettingsGroup.ORG, listOfNotNull(membersSettingsRow(members, words), historySettingsRow(history, words))),
    SettingsSection(SettingsGroup.INPUT, listOf(voice)),
)
