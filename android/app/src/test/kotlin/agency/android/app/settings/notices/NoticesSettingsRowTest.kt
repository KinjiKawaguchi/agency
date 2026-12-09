package agency.android.app.settings.notices

import agency.android.client.notices.Destination
import agency.android.client.notices.DestinationKind
import agency.android.client.notices.DestinationList
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class NoticesSettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var retried = 0
    private val long = Instant.now().minusSeconds(3 * 86_400)
    private fun list(vararg entries: Pair<DestinationKind, String>) = DestinationList(entries.map { (kind, label) -> Destination(kind, "id-$label", label, long) })
    private fun state(reading: Reading<DestinationList, Nothing>) = HomeReadState(reading) { retried++ }
    private fun row(reading: Reading<DestinationList, Nothing>) = noticesSettingsRow(state(reading), words)
    private val both = list(DestinationKind.BROWSER to "Chrome (MacBook)", DestinationKind.APP to "iPhone")

    @Test fun aGuestHasNoRow() {
        assertNull(noticesSettingsRow(null, words))
    }

    @Test fun theRowIsNamedByWhatItListsAndItsValueIsTheCountOfAWholeRead() {
        val one = row(Reading.Complete(both))!!
        assertEquals("notices", one.id)
        assertEquals("Where notices are sent", one.title)
        assertEquals("What tells you that something is waiting for you.", one.about)
        assertEquals(Reading.Complete("2"), one.value)
        assertEquals(Reading.Complete("0"), row(Reading.Complete(DestinationList(emptyList())))!!.value)
    }

    @Test fun aReadInProgressIsABarAndAFailureSaysItCouldNotBeRead() {
        assertEquals(Reading.Loading, row(Reading.Loading)!!.value)
        assertTrue(row(Reading.Unreadable(listOf(Failure("TRANSPORT"))))!!.value is Reading.Unreadable)
    }

    @Test fun theOpenRowListsEachPlaceByItsNameItsKindAndWhenItRegistered() {
        val shown = row(Reading.Complete(both))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.NOTICES, listOf(shown))), words, true) } }
        compose.onNodeWithText("Where notices are sent").performClick()
        compose.onNodeWithText("Chrome (MacBook)").assertExists()
        compose.onNodeWithText("iPhone").assertExists()
        compose.onNodeWithText("Browser").assertExists()
        compose.onNodeWithText("iPhone or Mac app").assertExists()
        compose.onAllNodesWithText("registered", substring = true).assertCountEquals(2)
        compose.onNodeWithTag("destinations-none").assertDoesNotExist()
    }

    @Test fun aNodeThatSendsNowhereSaysSoAndNeverAnEmptyList() {
        val none = row(Reading.Complete(DestinationList(emptyList())))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.NOTICES, listOf(none))), words, true) } }
        compose.onNodeWithText("Where notices are sent").performClick()
        compose.onNodeWithText("This node sends notices nowhere.").assertExists()
    }

    @Test fun anOpenRowOfAFailedReadSaysSoAndReadsAgainOnRequest() {
        val failed = row(Reading.Unreadable(listOf(Failure("TRANSPORT"))))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.NOTICES, listOf(failed))), words, true) } }
        compose.onNodeWithText("Where notices are sent").performClick()
        compose.onNodeWithText("Could not be read.").assertExists()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, retried)
    }

    @Test fun anOpenRowWhileTheListIsBeingReadDoesNotSayItFailedOrThatNothingIsSent() {
        val reading = row(Reading.Loading)!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.NOTICES, listOf(reading))), words, true) } }
        compose.onNodeWithText("Where notices are sent").performClick()
        compose.onNodeWithText("Could not be read.").assertDoesNotExist()
        compose.onNodeWithText("This node sends notices nowhere.").assertDoesNotExist()
    }
}
