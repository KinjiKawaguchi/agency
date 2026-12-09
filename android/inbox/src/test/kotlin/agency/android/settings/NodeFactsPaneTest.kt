package agency.android.settings

import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.node.NodeFactsPane
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class NodeFactsPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")

    private fun show(version: Reading<String, Nothing>, state: Reading<String, Nothing> = Reading.Complete("Connected")) =
        compose.setContent { InboxTheme { NodeFactsPane("node.example", version, state, words) } }

    @Test fun eachFactIsNamedAndSaysWhatTheNodeGave() {
        show(Reading.Complete("0.8.0"))
        compose.onNodeWithText("Address").assertExists()
        compose.onNodeWithText("node.example").assertExists()
        compose.onNodeWithText("Version").assertExists()
        compose.onNodeWithText("0.8.0").assertExists()
        compose.onNodeWithText("State").assertExists()
        compose.onNodeWithText("Connected").assertExists()
    }

    @Test fun aVersionBeingReadIsABarAndTheOtherFactsStay() {
        show(Reading.Loading)
        compose.onNodeWithTag("node-version-loading", useUnmergedTree = true).assertExists()
        compose.onNodeWithTag("node-state-loading", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithText("node.example").assertExists()
        compose.onNodeWithText("Connected").assertExists()
    }

    @Test fun aFactThatCouldNotBeReadSaysSoAndDrawsNoBar() {
        show(Reading.Unreadable(emptyList()), Reading.Unreadable(emptyList()))
        compose.onAllNodesWithText("Could not be read").assertCountEquals(2)
        compose.onNodeWithTag("node-version-loading", useUnmergedTree = true).assertDoesNotExist()
    }
}
