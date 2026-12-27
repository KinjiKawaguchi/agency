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
class DevicesRemovalPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("ja")
    private val names = mapOf("acme" to "Acme", "studio" to "Studio")
    private val own = "KEY-own"
    private val list = DeviceList(listOf(
        OrgDevices("acme", listOf(Device("d-own", own, "Pixel 9", "2026-12-02T09:30:00Z"), Device("d-pc", "KEY-pc", "会社のパソコン", "2026-12-05T09:30:00Z"), Device("d-ph", "KEY-ph", "予備のスマホ"))),
        OrgDevices("studio", listOf(Device("s-own", own, "Pixel 9"), Device("s-pc", "KEY-pc", "会社のパソコン"))),
    ), emptyList())
    private val pc = deviceRows(list, own).first { it.publicKey == "KEY-pc" }
    private val asked = mutableListOf<String>()
    private var confirmed = 0
    private var cancelled = 0
    private var opened = 0

    private fun ui(state: RemovalUiState = RemovalUiState(), orgNames: Map<String, String> = names) =
        DeviceRemovalUi(own, orgNames, state, { asked += it.id }, { confirmed++ }, { cancelled++ }, { opened++ })
    private fun show(state: RemovalUiState = RemovalUiState()) = compose.setContent { InboxTheme { DevicesRemovalPane(list, words, ui(state)) } }

    @Test fun thisAppsRowIsMarkedAndHasNoButtonWhileAnotherHasOne() {
        show()
        compose.onNodeWithTag("device-mark-d-own").assertTextEquals("この端末")
        compose.onNodeWithTag("device-remove-d-own").assertDoesNotExist()
        compose.onNodeWithTag("device-mark-d-pc").assertDoesNotExist()
        compose.onNodeWithTag("device-remove-d-pc").assertExists()
        compose.onNodeWithTag("device-remove-d-ph").assertExists()
        compose.onNodeWithText("12/02に登録").assertExists()
    }

    @Test fun pressingRemoveAsksForThatDeviceAndNoOtherButtonIsPressableWhileOneIsBeingRemoved() {
        show()
        compose.onNodeWithTag("device-remove-d-pc").performClick()
        assertEquals(listOf("d-pc"), asked)
    }

    @Test fun whileOneIsBeingRemovedItsRowSaysSoAndTheOtherButtonsAreOff() {
        show(RemovalUiState(removing = "KEY-pc"))
        compose.onNodeWithTag("device-removing-d-pc").assertTextEquals("解除しています…")
        compose.onNodeWithTag("device-remove-d-ph").assertIsNotEnabled()
        compose.onNodeWithTag("device-remove-d-pc").assertDoesNotExist()
    }

    @Test fun theConfirmationComesFromBelowWithTheDevicesNameAndWhatItCostsAndItsButtonsAct() {
        show(RemovalUiState(confirming = RemovalConfirm(pc, removalPlanOf(list, "KEY-pc", own), "7F3A-91C2-5E0D", QueuedCount(2, 1, 0, false))))
        compose.onNodeWithTag("removal-title").assertTextEquals("会社のパソコンの登録を解除しますか?")
        compose.onNodeWithTag("removal-body").assertTextEquals("会社のパソコン(照合コード 7F3A-91C2-5E0D)は、二度と署名できなくなります。")
        compose.onNodeWithTag("removal-orgs").assertTextEquals("Acme, Studio での登録が解除されます。")
        compose.onNodeWithTag("removal-counts").assertExists()
        compose.onNodeWithTag("removal-auth").assertTextEquals("この端末の認証（指紋か顔）が、組織ごとに 1 回あります。Acme と Studio で、2 回です。")
        compose.onNodeWithTag("removal-confirm").assertTextEquals("会社のパソコンの登録を解除").performClick()
        assertEquals(1, confirmed)
        compose.onNodeWithTag("removal-cancel").assertTextEquals("キャンセル").performClick()
        assertEquals(1, cancelled)
    }

    @Test fun noBandIsDrawnWhenTheNodeHoldsNoDecision() {
        show(RemovalUiState(confirming = RemovalConfirm(pc, removalPlanOf(list, "KEY-pc", own), "7F3A-91C2-5E0D", QueuedCount(0, 0, 0, false))))
        compose.onNodeWithTag("removal-counts").assertDoesNotExist()
    }

    @Test fun theLinesUnderARowAndTheNoticeAtTheFootAreDrawn() {
        show(RemovalUiState(notes = mapOf("KEY-pc" to listOf("Studio の分は、署名を待っています。もう一度「登録を解除」を押すと、続けます。")), notice = RemovalNotice("会社のパソコンのAcmeでの登録を解除しました。そこでは二度と署名できません。")))
        compose.onNodeWithTag("device-told-d-pc").assertTextEquals("Studio の分は、署名を待っています。もう一度「登録を解除」を押すと、続けます。")
        compose.onNodeWithTag("removal-notice").assertTextEquals("会社のパソコンのAcmeでの登録を解除しました。そこでは二度と署名できません。")
    }

    @Test fun theRequestsToAddAreToldAndTheButtonOpensTheInbox() {
        show()
        compose.onNodeWithTag("requests-title").assertTextEquals("登録の申し出")
        compose.onNodeWithText("新しいブラウザやアプリを登録したいという申し出は、インボックスに届きます。").assertExists()
        compose.onNodeWithTag("requests-open").assertTextEquals("インボックスで確かめる").performClick()
        assertEquals(1, opened)
    }
}
