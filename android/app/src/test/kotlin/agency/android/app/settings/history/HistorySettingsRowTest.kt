package agency.android.app.settings.history

import agency.android.client.organization.history.*
import agency.android.client.reading.Failure
import agency.android.client.reading.Missing
import agency.android.client.reading.MissingState
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.*
import agency.android.settings.history.HistoryReading
import agency.android.settings.history.HistoryState
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class HistorySettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var retried = 0
    private val at = java.time.Instant.parse("2026-11-02T09:30:00Z")
    private val entry = HistoryEntry(1, true, at, SignatureCheck.VALID, "root key ab12", true, null, listOf("add member carol"))
    private fun page(org: String) = HistoryPage(org, listOf(entry), false)
    private val source = OrgHistorySource { org, _ -> HistoryRead.Ready(page(org)) }
    private fun state(reading: HistoryReading, src: OrgHistorySource? = source) = HistoryState(reading, mapOf("acme" to "Acme"), src) { retried++ }
    private fun row(reading: HistoryReading, src: OrgHistorySource? = source) = historySettingsRow(state(reading, src), words)

    @Test fun noReadsAReadInProgressAndAnOwnerOfNoReadableOrgHaveNoRow() {
        assertNull(historySettingsRow(null, words))
        assertNull(row(Reading.Loading))
        assertNull(row(Reading.Complete(emptyList())))
        assertNull(row(Reading.Complete(listOf(page("acme"))), src = null))
    }

    @Test fun theRowHasNoValueAtItsEndBecauseTheNodeDoesNotSayWhichVersionIsTheLatest() {
        val one = row(Reading.Complete(listOf(page("acme"))))!!
        assertEquals("history", one.id)
        assertEquals("History", one.title)
        assertNull(one.value)
        assertNull(row(Reading.Partial(listOf(page("acme")), listOf(Missing("globex", MissingState.Unreadable, "TRANSPORT"))))!!.value)
        assertNull(row(Reading.Unreadable(listOf(Failure("TRANSPORT", "acme"))))!!.value)
    }

    @Test fun theOpenRowShowsTheVersionsAndAFailedReadSaysSoAndReadsAgainOnRequest() {
        val whole = row(Reading.Complete(listOf(page("acme"))))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(whole))), words, true) } }
        compose.onNodeWithText("History").performClick()
        compose.onNodeWithText("Version 1").assertExists()
    }

    @Test fun anOpenRowOfAFailedReadOffersToReadAgain() {
        val failed = row(Reading.Unreadable(listOf(Failure("TRANSPORT", "acme"))))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(failed))), words, true) } }
        compose.onNodeWithText("History").performClick()
        compose.onNodeWithText("Could not be read.").assertExists()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, retried)
    }

    @Test fun aSignInEndSaidByALaterPageReachesTheStateAndAnEndedStateOffersNoMoreToRead() {
        var ended = 0
        val more = HistoryPage("acme", listOf(entry), true)
        val failing = OrgHistorySource { _, _ -> HistoryRead.Failed(agency.android.client.node.Failure.NOT_ADMITTED) }
        val state = HistoryState(Reading.Complete(listOf(more)), mapOf("acme" to "Acme"), failing, end = { ended++ }) { retried++ }
        val row = historySettingsRow(state, words)!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(row))), words, true) } }
        compose.onNodeWithText("History").performClick()
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(1, ended)
    }

    @Test fun anEndedStateDrawsNoButtonToReadLaterVersions() {
        val more = HistoryPage("acme", listOf(entry), true)
        val state = HistoryState(Reading.Complete(listOf(more)), mapOf("acme" to "Acme"), source, isEnded = true) { retried++ }
        val row = historySettingsRow(state, words)!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(row))), words, true) } }
        compose.onNodeWithText("History").performClick()
        compose.onNodeWithText("Version 1").assertExists()
        compose.onNodeWithTag("history-more").assertDoesNotExist()
    }

    @Test fun aPartialReadShowsTheOrgsThatWereReadAndSaysTheRestCouldNotBe() {
        val part = row(Reading.Partial(listOf(page("acme")), listOf(Missing("globex", MissingState.Unreadable, "TRANSPORT"))))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(part))), words, true) } }
        compose.onNodeWithText("History").performClick()
        compose.onNodeWithText("Version 1").assertExists()
        compose.onNodeWithText("Could not be read.").assertExists()
    }
}
