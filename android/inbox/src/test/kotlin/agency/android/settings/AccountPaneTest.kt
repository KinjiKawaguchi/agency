package agency.android.settings

import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.account.AccountPane
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class AccountPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var changed = 0

    private fun show(name: Reading<String, Nothing>) = compose.setContent { InboxTheme { AccountPane(name, words, { changed++ }) } }

    @Test fun theNameIsWhatTheNodeGaveAndTheButtonChangesTheHomeNode() {
        show(Reading.Complete("Alice"))
        compose.onNodeWithTag("account-name").assertTextEquals("Alice")
        compose.onNodeWithText("Change home node").performClick()
        assertEquals(1, changed)
    }

    @Test fun aNameBeingReadIsABarAndNoWordStandsInItsPlace() {
        show(Reading.Loading)
        compose.onNodeWithTag("account-name-loading", useUnmergedTree = true).assertExists()
        compose.onNodeWithTag("account-name").assertDoesNotExist()
    }

    @Test fun aNameThatCouldNotBeReadSaysSoAndDrawsNoBar() {
        show(Reading.Unreadable(emptyList()))
        compose.onNodeWithText("Could not be read").assertExists()
        compose.onNodeWithTag("account-name-loading", useUnmergedTree = true).assertDoesNotExist()
    }
}
