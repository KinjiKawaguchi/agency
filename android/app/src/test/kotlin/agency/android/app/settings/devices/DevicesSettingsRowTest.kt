package agency.android.app.settings.devices

import agency.android.client.pairing.Device
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.OrgDevices
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.*
import agency.android.settings.devices.DevicesState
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
class DevicesSettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var retried = 0
    private fun list(vararg ids: String) = DeviceList(listOf(OrgDevices("acme", ids.map { Device(it, "key-$it", "Name $it") })), emptyList())
    private fun state(reading: Reading<DeviceList, Nothing>) = DevicesState(reading) { retried++ }
    private fun row(reading: Reading<DeviceList, Nothing>) = devicesSettingsRow(state(reading), words)

    @Test fun aGuestHasNoRow() {
        assertNull(devicesSettingsRow(null, words))
    }

    @Test fun theRowIsNamedAndItsValueIsTheCountOfTheDevicesOfAWholeRead() {
        val one = row(Reading.Complete(list("a", "b", "c")))!!
        assertEquals("browsers", one.id)
        assertEquals("Browsers and apps that sign", one.title)
        assertEquals("These browsers and apps can sign your decisions.", one.about)
        assertEquals(Reading.Complete("3"), one.value)
        assertEquals(Reading.Complete("0"), row(Reading.Complete(list()))!!.value)
    }

    @Test fun aReadInProgressIsABarAndAFailureSaysItCouldNotBeRead() {
        assertEquals(Reading.Loading, row(Reading.Loading)!!.value)
        assertTrue(row(Reading.Unreadable(listOf(Failure("TRANSPORT"))))!!.value is Reading.Unreadable)
    }

    @Test fun theOpenRowListsTheNamesAndNeverAKey() {
        val shown = row(Reading.Complete(list("a", "b")))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.SECURITY, listOf(shown))), words, true) } }
        compose.onNodeWithText("Browsers and apps that sign").performClick()
        compose.onNodeWithText("Name a").assertExists()
        compose.onNodeWithText("Name b").assertExists()
        compose.onNodeWithText("key-a", substring = true).assertDoesNotExist()
    }

    @Test fun anOpenRowOfAFailedReadSaysSoAndReadsAgainOnRequest() {
        val failed = row(Reading.Unreadable(listOf(Failure("TRANSPORT"))))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.SECURITY, listOf(failed))), words, true) } }
        compose.onNodeWithText("Browsers and apps that sign").performClick()
        compose.onNodeWithText("Could not be read.").assertExists()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, retried)
    }

    @Test fun anOpenRowWhileTheListIsBeingReadDoesNotSayItFailed() {
        val reading = row(Reading.Loading)!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.SECURITY, listOf(reading))), words, true) } }
        compose.onNodeWithText("Browsers and apps that sign").performClick()
        compose.onNodeWithText("Could not be read.").assertDoesNotExist()
    }
}
