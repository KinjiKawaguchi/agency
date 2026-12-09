package agency.android.settings.devices

import agency.android.client.pairing.Device
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.OrgDevices
import agency.android.inbox.InboxTheme
import androidx.compose.ui.semantics.SemanticsActions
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
class DevicesPaneTest {
    @get:Rule val compose = createComposeRule()
    private fun device(id: String, label: String, key: String = "KEY-$id") = Device(id, key, label)
    private fun list(vararg orgs: OrgDevices) = DeviceList(orgs.toList(), emptyList())

    @Test fun eachDeviceIsDrawnByItsNameAndNeverByItsKey() {
        val shown = list(OrgDevices("acme", listOf(device("d1", "Alice's phone"), device("d2", "Laptop"))))
        compose.setContent { InboxTheme { DevicesPane(shown) } }
        compose.onNodeWithText("Alice's phone").assertExists()
        compose.onNodeWithText("Laptop").assertExists()
        compose.onNodeWithText("KEY-d1", substring = true).assertDoesNotExist()
        compose.onNodeWithText("d1").assertDoesNotExist()
    }

    @Test fun aDeviceAddedToSeveralOrgsIsOneAndCountedOnce() {
        val shown = list(OrgDevices("acme", listOf(device("d1", "Phone"), device("d2", "Laptop"))), OrgDevices("globex", listOf(device("d1", "Phone"))))
        assertEquals(2, deviceCount(shown))
        compose.setContent { InboxTheme { DevicesPane(shown) } }
        compose.onAllNodesWithText("Phone").assertCountEquals(1)
        assertEquals(0, deviceCount(list(OrgDevices("acme", emptyList()))))
        assertEquals(0, deviceCount(list()))
    }

    @Test fun aNameIsMadePrintableAndCutAndDrawnAsPlainTextWithNoAction() {
        val long = "w".repeat(500)
        val shown = list(OrgDevices("acme", listOf(device("d1", "Ph‮one"), device("d2", long), device("d3", "see https://evil.example now"))))
        compose.setContent { InboxTheme { DevicesPane(shown) } }
        compose.onNodeWithText("Ph?one").assertExists()
        compose.onNodeWithText("w".repeat(200)).assertExists()
        compose.onNodeWithText(long).assertDoesNotExist()
        val node = compose.onNodeWithText("see https://evil.example now").fetchSemanticsNode()
        assertFalse(node.config.contains(SemanticsActions.OnClick))
        assertFalse(node.config.contains(SemanticsActions.OnLongClick))
    }
}
