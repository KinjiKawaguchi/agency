package agency.android.app.settings.account

import agency.android.app.desk.HostState
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.account.AccountPane

/**
 * The account's row: the name the home node gives the signed-in account, read the way the node's row is (the inbox read the host already made: only a whole one says it, a bar stands while it
 * is read, and any other says it could not be read), and below it the way to change the home node.
 */
internal fun accountSettingsRow(state: HostState, words: SettingsWords, onChangeHome: () -> Unit): SettingsRow {
    val name: Reading<String, Nothing> = when (val read = state.read) {
        is Reading.Complete -> Reading.Complete(shownLabel(read.value.me.account.label))
        Reading.Loading -> Reading.Loading
        is Reading.Partial, is Reading.Unreadable -> Reading.Unreadable(emptyList())
    }
    return SettingsRow("account", words.text("rows.account"), null, name) { AccountPane(name, words, onChangeHome) }
}
