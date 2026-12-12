package agency.android.app.settings.confirm

import agency.android.client.reading.Reading
import agency.android.inbox.decision.DecisionSession
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.confirm.ConfirmPane
import agency.android.settings.confirm.confirmValue
import androidx.compose.ui.Modifier

/**
 * The row of the confirmation before a decision, in the security group between the browsers and apps and the recovery key (the owner's answer to agency#3635, item F). It is the same value as
 * the confirmation's own check box: a decision session is where that value lives and is kept, so the row reads it from there and changes it there, and the next decision follows. A viewer who
 * signs no decision here (a guest, or a node that is not admitted) has no session, and no row.
 */
internal fun confirmSettingsRow(session: DecisionSession?, words: SettingsWords): SettingsRow? {
    if (session == null) return null
    val isOn = session.state.confirmBefore
    return SettingsRow("confirm", words.text("rows.confirm"), words.text("about.confirm"), Reading.Complete(confirmValue(isOn, words))) {
        ConfirmPane(isOn, { next -> session.change(session.state.copy(confirmBefore = next)) }, words, Modifier.weight(1f))
    }
}
