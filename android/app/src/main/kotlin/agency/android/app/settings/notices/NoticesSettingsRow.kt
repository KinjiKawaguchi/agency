package agency.android.app.settings.notices

import agency.android.app.desk.HostState
import agency.android.client.notices.DestinationList
import agency.android.client.reading.Reading
import agency.android.settings.HomeReadState
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.notices.DestinationsPane
import agency.android.settings.notices.destinationCount
import agency.android.settings.rememberHomeRead
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/** The places the admitted node sends notices to: none for a guest, and for a node that cannot say it. */
@Composable
internal fun hostDestinations(state: HostState): HomeReadState<DestinationList>? = state.destinations?.let { rememberHomeRead(it) }

/**
 * The row of where notices are sent, for a member: the browsers and apps the node sends them to. Its value is how many there are, from the list as it was read: a bar while it is read, and
 * 「読み込めません」 when it could not be. The row's name is the pane's own, since Android has no widgets for the web's 「通知とウィジェット」 to name; a switch for each kind of notice
 * waits for a way for this app to receive them, and stopping a place waits for its own change.
 */
internal fun noticesSettingsRow(destinations: HomeReadState<DestinationList>?, words: SettingsWords): SettingsRow? {
    val reading = destinations?.reading ?: return null
    val value: Reading<String, Nothing> = when (reading) {
        is Reading.Complete -> Reading.Complete(words.text("values.count", "count" to destinationCount(reading.value)))
        Reading.Loading -> Reading.Loading
        is Reading.Partial, is Reading.Unreadable -> Reading.Unreadable(emptyList())
    }
    return SettingsRow("notices", words.text("notices.title"), words.text("about.notices"), value) {
        when (reading) {
            is Reading.Complete -> DestinationsPane(reading.value, words, Modifier.weight(1f))
            Reading.Loading -> Unit
            is Reading.Partial, is Reading.Unreadable -> SettingsReadFailed(words, destinations.retry)
        }
    }
}
