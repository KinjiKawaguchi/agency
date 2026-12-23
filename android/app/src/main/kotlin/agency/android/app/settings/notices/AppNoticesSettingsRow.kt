package agency.android.app.settings.notices

import agency.android.app.desk.HostState
import agency.android.app.notices.AlwaysOnService
import agency.android.app.notices.NoticeKind
import agency.android.app.notices.alwaysOnFile
import agency.android.app.notices.noticeKindsFile
import agency.android.client.reading.Reading
import agency.android.inbox.snapshotSoFar
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect

/** The id of the row of this app's own notices. */
internal const val APP_NOTICES_ROW = "appNotices"

/** The kinds in the order the page lists them, each with the key of its words. */
private val KINDS = listOf(
    NoticeKind.REQUEST to "appNotices.request", NoticeKind.REPLY to "appNotices.reply", NoticeKind.DEVICE to "appNotices.device",
    NoticeKind.HELD_CHANGE to "appNotices.heldChange", NoticeKind.TEAM_NODE to "appNotices.teamNode",
)

/**
 * The row of the notices this app makes by itself, for a member (a guest is told nothing). Whether Android lets the app notify is read again each time the app comes back to
 * the front, so that a change made in the system's settings shows.
 */
@Composable
internal fun hostAppNoticesRow(state: HostState, enabled: Boolean, words: SettingsWords): SettingsRow? {
    if (state.devices == null) return null
    val context = LocalContext.current
    val file = remember(context) { noticeKindsFile(context) }
    var on by remember(file) { mutableStateOf(file.on()) }
    var isAllowed by remember(context) { mutableStateOf(areNoticesAllowed(context)) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { isAllowed = areNoticesAllowed(context) }
    val alwaysFile = remember(context) { alwaysOnFile(context) }
    var isAlwaysOn by remember(alwaysFile) { mutableStateOf(alwaysFile.isOn()) }
    val always = AlwaysChoice(isAlwaysOn) { isOn ->
        alwaysFile.set(isOn)
        isAlwaysOn = isOn
        if (isOn) AlwaysOnService.start(context) else AlwaysOnService.stop(context)
    }
    return appNoticesSettingsRow(words, on, offeredNoticeKinds(state), isAllowed, enabled, always, onSet = { kind, isOn -> file.set(kind, isOn); on = file.on() }) {
        context.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName))
    }
}

/** The kinds the home node lets the app tell of: a team's node only when the node says which are silent. While the inbox is not read the node has not said it. */
private fun offeredNoticeKinds(state: HostState): Set<NoticeKind> {
    val saysTeamNodes = state.read.snapshotSoFar()?.me?.teamNodes != null
    return NoticeKind.entries.filter { it != NoticeKind.TEAM_NODE || saysTeamNodes }.toSet()
}

/** Whether the always-connected mode is on, and what switches it. */
internal class AlwaysChoice(val isOn: Boolean, val set: (Boolean) -> Unit)

private fun areNoticesAllowed(context: Context): Boolean = context.getSystemService(NotificationManager::class.java).areNotificationsEnabled()

/** The row's value is how many of the [offered] kinds are on; its page has a switch for each of them and one for the always-connected mode, and says when the system keeps the app from notifying. */
internal fun appNoticesSettingsRow(
    words: SettingsWords, on: Set<NoticeKind>, offered: Set<NoticeKind>, isAllowed: Boolean, enabled: Boolean, always: AlwaysChoice, onSet: (NoticeKind, Boolean) -> Unit, onOpenSystem: () -> Unit,
): SettingsRow = SettingsRow(
    APP_NOTICES_ROW, words.text("rows.appNotices"), words.text("about.appNotices"), Reading.Complete(words.text("values.count", "count" to on.count { it in offered })),
) {
    AppNoticesPane(words, on, offered, isAllowed, enabled, always, onSet, onOpenSystem, Modifier.weight(1f))
}

@Composable
private fun AppNoticesPane(
    words: SettingsWords, on: Set<NoticeKind>, offered: Set<NoticeKind>, isAllowed: Boolean, enabled: Boolean, always: AlwaysChoice, onSet: (NoticeKind, Boolean) -> Unit, onOpenSystem: () -> Unit,
    modifier: Modifier,
) {
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (!isAllowed) {
            Text(words.text("appNotices.systemOff"), Modifier.testTag("app-notices-off"), color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedButton(onOpenSystem, Modifier.heightIn(min = 48.dp).testTag("app-notices-open"), enabled = enabled) { Text(words.text("appNotices.openSettings")) }
        }
        KINDS.filter { (kind, _) -> kind in offered }.forEach { (kind, key) ->
            SwitchLine(words.text(key), "app-notices-${kind.storedName}", kind in on, enabled) { onSet(kind, it) }
        }
        HorizontalDivider()
        SwitchLine(words.text("appNotices.always"), "app-notices-always", always.isOn, enabled, always.set)
        Text(words.text("appNotices.alwaysAbout"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun SwitchLine(label: String, tag: String, isOn: Boolean, enabled: Boolean, onSet: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag(tag).toggleable(isOn, enabled = enabled, role = Role.Switch, onValueChange = onSet),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        Switch(isOn, onCheckedChange = null, enabled = enabled)
    }
}
