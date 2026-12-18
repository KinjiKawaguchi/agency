package agency.android.app.settings.confirm

import agency.android.client.reading.Reading
import agency.android.inbox.decision.DecisionFlow
import agency.android.inbox.decision.DecisionScope
import agency.android.inbox.decision.DecisionSession
import agency.android.settings.SettingsWords
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Test

class ConfirmSettingsRowTest {
    private val words = SettingsWords.forLanguage("ja")
    private val saved = mutableListOf<Boolean>()

    private fun session(confirmBefore: Boolean) = DecisionSession(
        DecisionFlow(DecisionScope("https://node.example", "alice"), confirmBefore = confirmBefore), CoroutineScope(Dispatchers.Unconfined),
        { error("no decision is sent here") }, { saved += it },
    )

    @Test fun aViewerWhoSignsNoDecisionHereHasNoRow() {
        assertNull(confirmSettingsRow(null, words))
    }

    @Test fun theRowIsTheWebsRowByNameAndSaysWhetherTheConfirmationComes() {
        val on = confirmSettingsRow(session(true), words)!!
        assertEquals("confirm", on.id)
        assertEquals("決める前の確認", on.title)
        assertEquals("決定に署名する前に、確認の画面を出すかどうかです。", on.about)
        assertEquals(Reading.Complete("表示する"), on.value)
        assertEquals(Reading.Complete("表示しない"), confirmSettingsRow(session(false), words)!!.value)
    }

    @Test fun theRowReadsTheValueTheBoxChangesAndNothingIsKeptBesidesIt() {
        val session = session(true)
        // The check box of the confirmation turns it off, through the same session.
        session.change(session.state.copy(confirmBefore = false))
        assertEquals(listOf(false), saved)
        assertEquals(Reading.Complete("表示しない"), confirmSettingsRow(session, words)!!.value)
        // And the switch of the row turns it on again: the same value, kept the same way.
        session.change(session.state.copy(confirmBefore = true))
        assertEquals(listOf(false, true), saved)
        assertEquals(Reading.Complete("表示する"), confirmSettingsRow(session, words)!!.value)
    }
}
