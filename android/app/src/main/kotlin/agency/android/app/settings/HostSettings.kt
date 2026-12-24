package agency.android.app.settings

import agency.android.app.desk.HostState
import agency.android.app.desk.rememberHeldNames
import agency.android.app.settings.history.hostHistory
import agency.android.app.settings.history.historySettingsRow
import agency.android.app.settings.notices.hostDestinations
import agency.android.app.settings.plugins.hostPlugins
import agency.android.app.settings.plugins.pluginsSettingsRow
import agency.android.app.settings.plugins.unitLoader
import agency.android.app.settings.notices.noticesSettingsRow
import agency.android.settings.devices.DevicesState
import agency.android.settings.history.HistoryState
import agency.android.app.settings.confirm.confirmSettingsRow
import agency.android.app.settings.devices.devicesSettingsRow
import agency.android.app.settings.devices.hostDevices
import agency.android.app.settings.members.hostMembers
import agency.android.app.settings.members.hostSeatClaims
import agency.android.app.settings.members.membersSettingsRow
import agency.android.app.settings.account.accountSettingsRow
import agency.android.app.settings.node.nodeSettingsRow
import agency.android.app.settings.recovery.hostRecoveryKeys
import agency.android.app.settings.speed.hostSpeed
import agency.android.app.settings.speed.speedSettingsRow
import agency.android.app.settings.recovery.recoveryKeySettingsRow
import agency.android.settings.members.MembersState
import agency.android.app.settings.notices.hostAppNoticesRow
import agency.android.app.settings.voice.hostVoiceRow
import agency.android.settings.SettingsGroup
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsScreen
import agency.android.settings.SettingsSection
import agency.android.settings.SettingsWords
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration

/** What the settings read of the node for the rows that need a read of their own; a row whose read is absent (a guest, a node that does not serve it) has no row. */
internal class SettingsReads(
    val devices: DevicesState? = null, val members: MembersState? = null, val history: HistoryState? = null,
    val destinations: agency.android.settings.HomeReadState<agency.android.client.notices.DestinationList>? = null,
    val plugins: agency.android.settings.plugins.PluginsState? = null, val unitLoader: () -> agency.android.client.organization.Organizations? = { null },
    val recoveryKeys: agency.android.settings.HomeReadState<List<agency.android.client.organization.recovery.OrgRecoveryKey>>? = null,
    val speed: agency.android.settings.HomeReadState<agency.android.client.metrics.MetricsRead>? = null,
    val claims: agency.android.settings.members.SeatClaimsState? = null,
)

/** The settings tab: each group lists the rows the app has built for it. */
@Composable
internal fun HostSettings(
    enabled: Boolean, state: HostState, onOpenInbox: () -> Unit, onAddToOrg: (String) -> Unit, onChangeHome: () -> Unit = {},
    openRow: String? = null, onAskAnswered: () -> Unit = {}, onOpenOrganization: (() -> Unit)? = null,
) {
    val words = SettingsWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val members = hostMembers(state)
    val reads = SettingsReads(hostDevices(state), members, hostHistory(state), hostDestinations(state), hostPlugins(state), unitLoader(state), hostRecoveryKeys(state), hostSpeed(state), hostSeatClaims(state, members))
    SettingsScreen(settingsSections(state, words, hostVoiceRow(enabled), reads, state.decisions?.removal, onOpenInbox, rememberHeldNames(state), LocalConfiguration.current.locales[0], onAddToOrg, onChangeHome, hostAppNoticesRow(state, enabled, words), onOpenOrganization), words, enabled, openRow = openRow, onAskAnswered = onAskAnswered)
}

/**
 * The groups in the order the list draws them, and the rows each has: the account's devices, the node's for a member whose node can say its version, the owner's people and history, this app's notices and where the node sends notices, the voice row.
 */
internal fun settingsSections(
    state: HostState, words: SettingsWords, voice: SettingsRow, reads: SettingsReads,
    removal: agency.android.app.devices.DeviceRemovalController? = null, onOpenInbox: () -> Unit = {},
    heldNames: agency.android.client.held.HeldNames? = agency.android.client.held.HeldNames.NONE,
    locale: java.util.Locale = java.util.Locale.getDefault(), onAddToOrg: (String) -> Unit = {}, onChangeHome: () -> Unit = {}, appNotices: SettingsRow? = null,
    onOpenOrganization: (() -> Unit)? = null,
): List<SettingsSection> = listOf(
    SettingsSection(SettingsGroup.SECURITY, securityRows(devicesSettingsRow(reads.devices, words, removal, orgNamesOf(state), onOpenInbox, onAddToOrg), confirmSettingsRow(state.decisions?.session, words), recoveryKeySettingsRow(reads.recoveryKeys, words))),
    SettingsSection(SettingsGroup.CONNECTIONS, listOfNotNull(accountSettingsRow(state, words, onChangeHome), nodeSettingsRow(state, words), speedSettingsRow(reads.speed, state, words, locale))),
    SettingsSection(SettingsGroup.ORG, listOfNotNull(membersSettingsRow(reads.members, words, heldNames, onOpenOrganization, reads.claims), historySettingsRow(reads.history, words), pluginsSettingsRow(reads.plugins, reads.unitLoader, words))),
    SettingsSection(SettingsGroup.NOTICES, listOfNotNull(appNotices, noticesSettingsRow(reads.destinations, words))),
    SettingsSection(SettingsGroup.INPUT, listOf(voice)),
)

/** The security group's rows in the owner's order: the browsers and apps that can sign, then the confirmation before a decision (agency#3635, item F), then the recovery key. A row that is not there is left out. */
internal fun securityRows(devices: SettingsRow?, confirm: SettingsRow?, recoveryKey: SettingsRow?): List<SettingsRow> = listOfNotNull(devices, confirm, recoveryKey)

/** The orgs of the signed-in account by their names, as the inbox read gave them: what a removal says in place of an org's id. */
internal fun orgNamesOf(state: HostState): Map<String, String> = (state.read as? agency.android.client.reading.Reading.Complete)?.value?.me?.orgs?.associate { it.id to it.label }.orEmpty()
