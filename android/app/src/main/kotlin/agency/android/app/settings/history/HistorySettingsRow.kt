package agency.android.app.settings.history

import agency.android.app.desk.HostState
import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.history.HistoryPane
import agency.android.settings.history.HistoryState
import agency.android.settings.history.rememberHistory
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier

/** The owner's reads of the orgs' histories for this admission, made when the settings are shown; none for a guest or a node that cannot serve them. */
@Composable
internal fun hostHistory(state: HostState): HistoryState? {
    val home = state.organizations ?: return null
    val session by home.organizationSession.collectAsState()
    return key(home) { rememberHistory(session, home::organizations) }
}

/**
 * The row of the orgs' change histories, the owner's alone. Like the people row it is left out until the reads have answered and when no org is readable, and kept when a read failed. It has no
 * value at its end: the node does not say which version is the latest, so the row says nothing of it.
 */
internal fun historySettingsRow(history: HistoryState?, words: SettingsWords): SettingsRow? {
    val reading = history?.reading ?: return null
    val title = words.text("rows.history")
    val about = words.text("about.history")
    val source = history.source
    return when (reading) {
        Reading.Loading -> null
        is Reading.Complete -> if (reading.value.isEmpty() || source == null) null else SettingsRow("history", title, about, null) {
            HistoryPane(reading.value, history.orgNames, words, { org, after -> source.read(org, after) }, Modifier.weight(1f),
                isEnded = history.isEnded, onSignInEnded = history.end)
        }
        is Reading.Partial -> SettingsRow("history", title, about, null) {
            if (source != null) HistoryPane(reading.readSoFar, history.orgNames, words, { org, after -> source.read(org, after) }, Modifier.weight(1f),
                isEnded = history.isEnded, onSignInEnded = history.end)
            SettingsReadFailed(words, history.retry)
        }
        is Reading.Unreadable -> SettingsRow("history", title, about, null) {
            SettingsReadFailed(words, history.retry)
        }
    }
}
