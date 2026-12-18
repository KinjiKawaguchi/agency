package agency.android.app.settings.account

import agency.android.app.desk.HostState
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.account.AccountPane

/**
 * The account's row: the name the home node gives the signed-in account, from the inbox read the host already made, and below it the way to change the home node. There is no row
 * until that read is whole, and none for a guest, who has no account to name: a bar or a failure in this row would stand for a name the node has not given.
 */
internal fun accountSettingsRow(state: HostState, words: SettingsWords, onChangeHome: () -> Unit): SettingsRow? {
    val me = (state.read as? Reading.Complete)?.value?.me?.takeUnless { it.isGuest } ?: return null
    val name = Reading.Complete(shownLabel(me.account.label))
    return SettingsRow("account", words.text("rows.account"), null, name) { AccountPane(name, words, onChangeHome) }
}
