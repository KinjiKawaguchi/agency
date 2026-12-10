package agency.android.app.settings.recovery

import agency.android.client.node.Failure as NodeFailureReason
import agency.android.client.node.NodeFailure
import agency.android.client.organization.ChartRead
import agency.android.client.organization.OrganizationRef
import agency.android.client.organization.Organizations
import agency.android.client.organization.recovery.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.HomeReadState
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.Column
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
class RecoveryKeySettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var retried = 0
    private val acme = OrgRecoveryKey("acme", "Acme", RecoveryKeyState.NOT_MADE)

    private fun state(reading: Reading<List<OrgRecoveryKey>, Nothing>) = HomeReadState(reading) { retried++ }

    @Test fun noReadAndAReadInProgressHaveNoRowYet() {
        assertNull(recoveryKeySettingsRow(null, words))
        assertNull(recoveryKeySettingsRow(state(Reading.Loading), words))
    }

    @Test fun anOwnerOfNoOrgsRootKeyHasNoRow() {
        assertNull(recoveryKeySettingsRow(state(Reading.Complete(emptyList())), words))
    }

    @Test fun theRowSaysTheWorstKeyAtItsEndAndOpensTheKeysPane() {
        val row = recoveryKeySettingsRow(state(Reading.Complete(listOf(acme, OrgRecoveryKey("lab", "Lab", RecoveryKeyState.MADE)))), words)!!
        assertEquals("recoveryKey", row.id)
        assertEquals(words.text("rows.recoveryKey"), row.title)
        assertEquals(words.text("about.recoveryKey"), row.about)
        assertEquals(Reading.Complete("Not made yet"), row.value)
        compose.setContent { InboxTheme { Column { row.detail(this) } } }
        compose.onNodeWithTag("recovery-command-acme").assertExists()
        compose.onNodeWithTag("recovery-command-lab").assertExists()
    }

    private fun failedRowIsDrawnAndReadsAgainOnRequest(reading: Reading<List<OrgRecoveryKey>, Nothing>) {
        val row = recoveryKeySettingsRow(state(reading), words)!!
        assertEquals(Reading.Unreadable<Nothing>(emptyList()), row.value)
        compose.setContent { InboxTheme { Column { row.detail(this) } } }
        compose.onNodeWithText(words.text("failed.title")).assertExists()
        compose.onNodeWithText(words.text("failed.retry")).performClick()
        assertEquals(1, retried)
    }

    @Test fun anUnreadableReadKeepsTheRowSaysSoAndOffersToReadAgain() = failedRowIsDrawnAndReadsAgainOnRequest(Reading.Unreadable(emptyList()))

    @Test fun aReadOnlyInPartKeepsTheRowSaysSoAndOffersToReadAgain() = failedRowIsDrawnAndReadsAgainOnRequest(Reading.Partial(listOf(acme), emptyList()))

    @Test fun aReadIsTheOrgsKeysNothingForAGuestOrANodeThatCannotSayItAndAFailureIsRaised() {
        fun load(source: RecoveryKeysSource?) = readKeys { object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", "Acme", true))
            override fun chart(org: String) = ChartRead.Unsupported
            override val recoveryKeys = source
        } }
        assertEquals(listOf(acme), load(RecoveryKeysSource { RecoveryKeysRead.Ready(listOf(acme)) }))
        assertEquals(emptyList<OrgRecoveryKey>(), load(RecoveryKeysSource { RecoveryKeysRead.Denied }))
        assertEquals(emptyList<OrgRecoveryKey>(), load(null))
        val failure = assertThrows(NodeFailure::class.java) { load(RecoveryKeysSource { RecoveryKeysRead.Failed(NodeFailureReason.NOT_ADMITTED) }) }
        assertEquals(NodeFailureReason.NOT_ADMITTED, failure.reason)
    }
}
