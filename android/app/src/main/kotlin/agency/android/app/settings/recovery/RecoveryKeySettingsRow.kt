package agency.android.app.settings.recovery

import agency.android.app.desk.HostState
import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.recovery.OrgRecoveryKey
import agency.android.client.organization.recovery.RecoveryKeysRead
import agency.android.client.reading.Reading
import agency.android.settings.HomeReadState
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.recovery.RecoveryKeyPane
import agency.android.settings.recovery.recoveryKeyValue
import agency.android.settings.rememberHomeRead
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier

/** The owner's read of the orgs' recovery keys for this admission, made when the settings are shown and again when the app returns to them; none for a node that cannot say it. */
@Composable
internal fun hostRecoveryKeys(state: HostState): HomeReadState<List<OrgRecoveryKey>>? {
    val home = state.organizations ?: return null
    val session by home.organizationSession.collectAsState()
    return key(home) { rememberHomeRead(remember(session) { { readKeys(home::organizations) } }) }
}

/** One read: the orgs whose root key the node holds (none for a guest, who is not asked), or the failure of the node's answer. */
internal fun readKeys(load: () -> agency.android.client.organization.Organizations): List<OrgRecoveryKey> =
    when (val read = load().recoveryKeys?.read()) {
        null, RecoveryKeysRead.Denied -> emptyList()
        is RecoveryKeysRead.Ready -> read.keys
        is RecoveryKeysRead.Failed -> throw NodeFailure(read.reason)
    }

/**
 * The row of whether each org has a recovery key, the owner's alone. Like the people row it is left out until the read has answered and when no org's root key is the node's (a guest, or anyone who
 * is not the owner), and kept when a read failed, so that the owner does not lose it in an outage. Its value is the worst of the orgs' keys; opened, it says each and the command that makes or
 * replaces it. It never offers to make the key.
 */
internal fun recoveryKeySettingsRow(keys: HomeReadState<List<OrgRecoveryKey>>?, words: SettingsWords): SettingsRow? {
    val reading = keys?.reading ?: return null
    val title = words.text("rows.recoveryKey")
    val about = words.text("about.recoveryKey")
    return when (reading) {
        Reading.Loading -> null
        is Reading.Complete -> if (reading.value.isEmpty()) null else SettingsRow("recoveryKey", title, about, Reading.Complete(recoveryKeyValue(reading.value, words)!!)) {
            RecoveryKeyPane(reading.value, words, Modifier.weight(1f))
        }
        is Reading.Partial, is Reading.Unreadable -> SettingsRow("recoveryKey", title, about, Reading.Unreadable(emptyList())) {
            SettingsReadFailed(words, keys.retry)
        }
    }
}
