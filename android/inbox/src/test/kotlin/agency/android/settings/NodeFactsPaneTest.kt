package agency.android.settings

import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.node.NodeFactsPane
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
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

    private var changed = 0

    private fun show(version: Reading<String, Nothing>?, state: Reading<String, Nothing> = Reading.Complete("Connected")) =
        compose.setContent { InboxTheme { NodeFactsPane("node.example", version, state, words, { changed++ }) } }

    @Test fun theButtonBelowTheFactsChangesTheHomeNode() {
        show(Reading.Complete("0.8.0"))
        compose.onNodeWithText("Change home node").performClick()
        assertEquals(1, changed)
    }

    @Test fun theButtonIsReachedOnAScreenTooLowForThePane() {
        compose.setContent {
            InboxTheme {
                Box(Modifier.height(160.dp)) {
                    NodeFactsPane("node.example", Reading.Complete("0.8.0"), Reading.Complete("Connected"), words, { changed++ })
                }
            }
        }
        compose.onNodeWithText("Change home node").performScrollTo().assertIsDisplayed().performClick()
        assertEquals(1, changed)
    }

    @Test fun aVersionThatIsNotAskedForHasNoLineAndTheButtonStays() {
        show(null)
        compose.onNodeWithText("Version").assertDoesNotExist()
        compose.onNodeWithTag("node-version-loading", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithText("node.example").assertExists()
        compose.onNodeWithText("Connected").assertExists()
        compose.onNodeWithTag("node-change-home").assertExists()
    }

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
