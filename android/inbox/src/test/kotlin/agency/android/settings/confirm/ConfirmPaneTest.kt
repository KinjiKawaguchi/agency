package agency.android.settings.confirm

import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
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
class ConfirmPaneTest {
    @get:Rule val compose = createComposeRule()
    private val ja = SettingsWords.forLanguage("ja")
    private val en = SettingsWords.forLanguage("en")

    @Test fun theRowSaysWhetherTheConfirmationComesInTheWebsWords() {
        assertEquals("表示する", confirmValue(true, ja))
        assertEquals("表示しない", confirmValue(false, ja))
        assertEquals("Ask", confirmValue(true, en))
        assertEquals("Do not ask", confirmValue(false, en))
    }

    @Test fun theSwitchIsOnWhenTheConfirmationComesAndSaysWhatPressingDecideDoes() {
        compose.setContent { InboxTheme { ConfirmPane(true, {}, ja) } }
        compose.onNodeWithTag("confirm-switch").assertIsOn()
        compose.onNodeWithTag("confirm-note").assertTextEquals("「決める」を押すと、確認の画面が出ます。")
    }

    @Test fun theSwitchIsOffWhenTheBoxWasTickedAndTheNoteSaysThatTheConfirmationComesAfterAChangedExplanationAnyway() {
        compose.setContent { InboxTheme { ConfirmPane(false, {}, ja) } }
        compose.onNodeWithTag("confirm-switch").assertIsOff()
        compose.onNodeWithTag("confirm-note").assertTextEquals(ja.text("confirm.offNote"))
        assertTrue(ja.text("confirm.offNote").contains("書き直された説明を読んだあとは"))
    }

    @Test fun turningTheSwitchReportsTheNewValueAndTheScreenFollowsIt() {
        val reported = mutableListOf<Boolean>()
        compose.setContent {
            var isOn by mutableStateOf(false)
            InboxTheme { ConfirmPane(isOn, { reported += it; isOn = it }, ja) }
        }
        compose.onNodeWithTag("confirm-switch").performClick()
        assertEquals(listOf(true), reported)
    }

    @Test fun theHintNamesTheBoxByItsOwnWordsExactly() {
        assertEquals("署名のあとは取り消せません。インボックスで確認の画面の「次回から、この確認を表示しない（設定でいつでも戻せます）」を入れると、ここがオフになります。", ja.text("confirm.hint"))
        assertEquals("It cannot be taken back once signed. Choosing “Do not ask again (you can turn it back on in the settings)” in the confirmation turns this off.", en.text("confirm.hint"))
        compose.setContent { InboxTheme { ConfirmPane(true, {}, ja) } }
        compose.onNodeWithTag("confirm-hint").assertTextEquals(ja.text("confirm.hint"))
        val box = agency.android.inbox.InboxWords.forLanguage("ja").text("confirm.skip")
        assertEquals("次回から、この確認を表示しない（設定でいつでも戻せます）", box)
        assertTrue(ja.text("confirm.hint").contains("「$box」"))
    }
}
