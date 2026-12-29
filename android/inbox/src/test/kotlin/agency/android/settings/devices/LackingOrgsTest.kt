package agency.android.settings.devices

import agency.android.client.pairing.*
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
class LackingOrgsTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("ja")
    private val names = mapOf("acme" to "Acme", "studio" to "Studio", "lab" to "Lab")
    private val own = "KEY-own"
    private fun device(id: String, key: String) = Device(id, key, "Pixel 9")
    private val inAcmeOnly = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own))), OrgDevices("studio", listOf(device("s-pc", "KEY-pc")))), emptyList())
    private val inEvery = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own))), OrgDevices("studio", listOf(device("s-own", own)))), emptyList())
    private val request = DeviceRequest(own, "d-own", "AAAA-BBBB", "Pixel 9")
    private val opened = mutableListOf<String>()

    private fun show(list: DeviceList, code: String? = "7F3A-91C2") = compose.setContent {
        InboxTheme { lackingOrgs(list, own)?.let { LackingOrgsBlock(it, names, words, code, onAddTo = { org -> opened += org }) } }
    }

    @Test fun aKeyInEveryOrgOrInNoneOrNotYetKnownLacksNothing() {
        assertNull(lackingOrgs(inEvery, own))
        assertNull(lackingOrgs(inAcmeOnly, "KEY-nobody"))
        assertNull(lackingOrgs(inAcmeOnly, null))
    }

    @Test fun theOrgsThatDoNotHoldTheKeyAreNamedInTheOrderOfTheListWhileAnotherDoes() {
        val list = DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own))), OrgDevices("studio", emptyList()), OrgDevices("lab", listOf(device("l-pc", "KEY-pc")))), emptyList())
        assertEquals(LackingOrgs(listOf("studio", "lab"), isAsked = false), lackingOrgs(list, own))
    }

    @Test fun aRequestOfThisKeyIsAskedAndARequestOfAnotherKeyIsNot() {
        assertTrue(lackingOrgs(inAcmeOnly.copy(requests = listOf(request)), own)!!.isAsked)
        assertFalse(lackingOrgs(inAcmeOnly.copy(requests = listOf(request.copy(publicKey = "KEY-pc"))), own)!!.isAsked)
    }

    @Test fun beforeAskingTheOrgsAreNamedAndTheButtonHandsOverTheFirstOfThem() {
        show(DeviceList(listOf(OrgDevices("acme", listOf(device("d-own", own))), OrgDevices("studio", emptyList()), OrgDevices("lab", emptyList())), emptyList()))
        compose.onNodeWithText("Studio と Labには、まだ登録されていません").assertExists()
        compose.onNodeWithText("Studio と Labで決定したりメッセージを送ったりするには、Studio と Labでも登録が必要です。").assertExists()
        compose.onNodeWithTag("lacking-code").assertDoesNotExist()
        compose.onNodeWithTag("lacking-add").assertTextEquals("Studio と Labへの登録をリクエスト").performClick()
        assertEquals(listOf("studio"), opened)
    }

    @Test fun whileTheRequestWaitsTheWaitingLineAndThePairingCodeAreShownAndNoButton() {
        show(inAcmeOnly.copy(requests = listOf(request)))
        compose.onNodeWithTag("lacking-waiting").assertTextEquals("このアプリの承認を待っています")
        compose.onNodeWithText("自動", substring = true).assertDoesNotExist()
        compose.onNodeWithText("この端末の照合コード").assertExists()
        compose.onNodeWithTag("lacking-code").assertTextEquals("7F3A-91C2")
        compose.onNodeWithTag("lacking-add").assertDoesNotExist()
    }

    @Test fun noCodeIsDrawnUntilTheKeyIsReadAndNothingAtAllWhenTheKeyIsInEveryOrg() {
        show(inAcmeOnly.copy(requests = listOf(request)), code = null)
        compose.onNodeWithTag("lacking-waiting").assertExists()
        compose.onNodeWithTag("lacking-code").assertDoesNotExist()
        assertNull(lackingOrgs(inEvery.copy(requests = listOf(request)), own))
    }

    @Test fun thePaneGivesTheBlockThisAppsPairingCodeWhileTheRequestWaits() {
        compose.setContent {
            InboxTheme { DevicesRemovalPane(inAcmeOnly.copy(requests = listOf(request)), words, DeviceRemovalUi(own, names, RemovalUiState(), {}, {}, {}, {}, "7F3A-91C2")) }
        }
        compose.onNodeWithTag("lacking-code").assertTextEquals("7F3A-91C2")
    }

    @Test fun thePaneDrawsTheBlockOnlyForAKeyThatLacksAnOrg() {
        fun pane(list: DeviceList) = compose.setContent {
            InboxTheme { DevicesRemovalPane(list, words, DeviceRemovalUi(own, names, RemovalUiState(), {}, {}, {}, {}, "7F3A-91C2") { opened += it }) }
        }
        pane(inAcmeOnly)
        compose.onNodeWithTag("lacking-orgs").assertExists()
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
class DevicesPaneWithoutLackingTest {
    @get:Rule val compose = createComposeRule()

    @Test fun aKeyInEveryOrgGetsNoBlock() {
        val list = DeviceList(listOf(OrgDevices("acme", listOf(Device("d-own", "KEY-own", "Pixel 9"))), OrgDevices("studio", listOf(Device("s-own", "KEY-own", "Pixel 9")))), emptyList())
        compose.setContent { InboxTheme { DevicesRemovalPane(list, SettingsWords.forLanguage("ja"), DeviceRemovalUi("KEY-own", emptyMap(), RemovalUiState(), {}, {}, {}, {})) } }
        compose.onNodeWithTag("lacking-orgs").assertDoesNotExist()
        compose.onNodeWithTag("requests-title").assertExists()
    }
}
