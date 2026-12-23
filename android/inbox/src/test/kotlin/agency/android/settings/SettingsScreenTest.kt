package agency.android.settings

import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import androidx.activity.OnBackPressedDispatcher
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class SettingsScreenTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")

    private fun row(id: String, title: String, value: Reading<String, Nothing> = Reading.Complete("$id value"), about: String? = "$id about") =
        SettingsRow(id, title, about, value) { Column { Text("$id screen") } }

    private fun show(sections: List<SettingsSection>, enabled: Boolean = true, onBack: (OnBackPressedDispatcher) -> Unit = {}) {
        compose.setContent {
            onBack(LocalOnBackPressedDispatcherOwner.current!!.onBackPressedDispatcher)
            InboxTheme { SettingsScreen(sections, words, enabled) }
        }
    }

    @Test fun eachGroupIsHeadedByItsNameAndListsItsRowsWithTheirValuesAtTheEnd() {
        show(listOf(
            SettingsSection(SettingsGroup.CONNECTIONS, listOf(row("node", "Home node"))),
            SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input"), row("other", "Other"))),
        ))
        compose.onAllNodes(isHeading()).assertCountEquals(2)
        compose.onNode(hasText("Connections") and isHeading()).assertExists()
        compose.onNode(hasText("Input") and isHeading()).assertExists()
        listOf("Home node" to "node value", "Voice input" to "voice value", "Other" to "other value").forEach { (title, value) ->
            val line = compose.onNodeWithText(title).fetchSemanticsNode().boundsInRoot
            val state = compose.onNodeWithText(value, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
            assertTrue("$value is at the end of its row", line.right - state.right < line.width / 10)
            assertTrue("$value follows $title", state.left > compose.onNodeWithText(title, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot.right)
        }
        val top = { title: String -> compose.onNodeWithText(title).fetchSemanticsNode().boundsInRoot.top }
        assertTrue("groups keep the order they are given", top("Home node") < top("Voice input"))
        assertTrue("rows keep the order they are given", top("Voice input") < top("Other"))
    }

    @Test fun aGroupWithNoRowIsNotDrawn() {
        show(listOf(SettingsSection(SettingsGroup.SECURITY, emptyList()), SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input")))))
        compose.onAllNodes(isHeading()).assertCountEquals(1)
        compose.onNodeWithText("Security").assertDoesNotExist()
    }

    @Test fun aRowOpensItsScreenUnderItsNameAndItsLine_andTheWayBackReturnsToTheList() {
        show(listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input"), row("other", "Other")))))
        compose.onNodeWithTag("settings-back").assertDoesNotExist()
        compose.onNodeWithText("Voice input").performClick()
        compose.onNodeWithText("voice screen").assertExists()
        compose.onNodeWithText("voice about").assertExists()
        compose.onNode(hasText("Voice input") and isHeading()).assertExists()
        compose.onNodeWithText("other screen").assertDoesNotExist()
        compose.onNodeWithText("Other").assertDoesNotExist()
        compose.onNodeWithContentDescription("Settings").assertExists()
        compose.onNodeWithTag("settings-back").performClick()
        compose.onNodeWithText("voice screen").assertDoesNotExist()
        compose.onNodeWithText("Other").assertExists()
    }

    @Test fun androidBackReturnsFromTheOpenRowToTheList() {
        lateinit var back: OnBackPressedDispatcher
        show(listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input")))), onBack = { back = it })
        compose.onNodeWithText("Voice input").performClick()
        compose.onNodeWithText("voice screen").assertExists()
        compose.runOnIdle { back.onBackPressed() }
        compose.onNodeWithText("voice screen").assertDoesNotExist()
        compose.onNodeWithText("Voice input").assertExists()
    }

    @Test fun aRowThatSaysNothingOfItselfDrawsNoLine() {
        show(listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input", about = null)))))
        compose.onNodeWithText("Voice input").performClick()
        compose.onNodeWithText("voice screen").assertExists()
        compose.onNodeWithText("voice about").assertDoesNotExist()
    }

    @Test fun whileTheScreenIsNotAllowedToChangeAnythingNoRowOpens() {
        show(listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input")))), enabled = false)
        compose.onNodeWithText("Voice input").assertIsNotEnabled().performClick()
        compose.onNodeWithText("voice screen").assertDoesNotExist()
    }

    @Test fun aValueNotYetReadIsABarAndTheRowsOwnWordsStay() {
        show(listOf(SettingsSection(SettingsGroup.CONNECTIONS, listOf(row("node", "Home node", Reading.Loading)))))
        compose.onNodeWithText("Home node").assertExists()
        compose.onNodeWithTag("settings-value-loading-node", useUnmergedTree = true).assertExists()
        compose.onNodeWithText("node value", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithText("Could not be read", useUnmergedTree = true).assertDoesNotExist()
    }

    @Test fun aRowWithNoValueSaysNothingAtItsEndNeitherABarNorAFailure() {
        show(listOf(SettingsSection(SettingsGroup.ORG, listOf(SettingsRow("history", "History", null, null) { Text("history screen") }))))
        compose.onNodeWithText("History").assertExists()
        compose.onNodeWithTag("settings-value-loading-history", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithText("Could not be read", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithText("History").performClick()
        compose.onNodeWithText("history screen").assertExists()
    }

    @Test fun aValueThatCouldNotBeReadSaysSoAndNeverShowsABar() {
        show(listOf(SettingsSection(SettingsGroup.CONNECTIONS, listOf(row("node", "Home node", Reading.Unreadable<Nothing>(emptyList()))))))
        compose.onNodeWithText("Could not be read", useUnmergedTree = true).assertExists()
        compose.onNodeWithTag("settings-value-loading-node", useUnmergedTree = true).assertDoesNotExist()
    }

    @Test fun anOpenRowThatIsNoLongerListedIsNotDrawnOpen() {
        var sections by mutableStateOf(listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input"), row("other", "Other")))))
        compose.setContent { InboxTheme { SettingsScreen(sections, words, true) } }
        compose.onNodeWithText("Voice input").performClick()
        compose.onNodeWithText("voice screen").assertExists()
        compose.runOnIdle { sections = listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("other", "Other")))) }
        compose.onNodeWithText("voice screen").assertDoesNotExist()
        compose.onNodeWithText("Other").assertExists()
        compose.runOnIdle { sections = listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input"), row("other", "Other")))) }
        compose.onNodeWithText("voice screen").assertDoesNotExist()
        compose.onNodeWithText("Voice input").assertExists()
    }

    private val twoRows = listOf(SettingsSection(SettingsGroup.INPUT, listOf(row("voice", "Voice input"), row("other", "Other"))))

    @Test @Config(qualifiers = "en-w900dp-h700dp")
    fun onAWideScreenTheFirstRowsPageStandsBesideTheList_andItsRowIsTheMarkedOne() {
        show(twoRows)
        compose.onNodeWithTag("settings-row-voice").assertIsSelected()
        compose.onNodeWithTag("settings-row-other").assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.Selected))
        compose.onNodeWithTag("settings-back").assertDoesNotExist()
        val line = compose.onNodeWithTag("settings-row-voice").fetchSemanticsNode().boundsInRoot
        val page = compose.onNodeWithText("voice screen").fetchSemanticsNode().boundsInRoot
        assertTrue("the page is beside the list", page.left >= line.right)
    }

    @Test @Config(qualifiers = "en-w900dp-h700dp")
    fun onAWideScreenAChosenRowsPageTakesTheFirstOnesPlace_andTheListStays() {
        show(twoRows)
        compose.onNodeWithText("Other").performClick()
        compose.onNodeWithText("other screen").assertExists()
        compose.onNodeWithText("voice screen").assertDoesNotExist()
        compose.onNodeWithTag("settings-row-other").assertIsSelected()
        compose.onNodeWithTag("settings-row-voice").assertExists()
    }

    @Test @Config(qualifiers = "en-w900dp-h700dp")
    fun onAWideScreenTheAccountsPageIsNotDrawnUnasked_unlessItIsTheOnlyRow() {
        var sections by mutableStateOf(listOf(SettingsSection(SettingsGroup.CONNECTIONS, listOf(row("account", "Account"), row("node", "Home node")))))
        compose.setContent { InboxTheme { SettingsScreen(sections, words, true) } }
        compose.onNodeWithText("node screen").assertExists()
        compose.onNodeWithText("account screen").assertDoesNotExist()
        compose.runOnIdle { sections = listOf(SettingsSection(SettingsGroup.CONNECTIONS, listOf(row("account", "Account")))) }
        compose.onNodeWithText("account screen").assertExists()
    }

    @Test @Config(qualifiers = "en-w900dp-h700dp")
    fun whenTheScreenNarrowsAPageNobodyChoseGivesWayToTheList_andAChosenOneStaysOpen() {
        var width by mutableStateOf(900.dp)
        compose.setContent { InboxTheme { Box { SettingsScreen(twoRows, words, true, Modifier.width(width)) } } }
        compose.runOnIdle { width = 400.dp }
        compose.onNodeWithText("voice screen").assertDoesNotExist()
        compose.onNodeWithTag("settings-row-other").assertExists()
        compose.runOnIdle { width = 900.dp }
        compose.onNodeWithText("Other").performClick()
        compose.runOnIdle { width = 400.dp }
        compose.onNodeWithText("other screen").assertExists()
        compose.onNodeWithTag("settings-row-voice").assertDoesNotExist()
        compose.onNodeWithTag("settings-back").performClick()
        compose.onNodeWithTag("settings-row-voice").assertExists()
    }

    @Test @Config(qualifiers = "en-w900dp-h700dp")
    fun onAWideScreenAndroidBackIsLeftToWhatHoldsTheSettings() {
        lateinit var back: OnBackPressedDispatcher
        var left = 0
        compose.setContent {
            back = LocalOnBackPressedDispatcherOwner.current!!.onBackPressedDispatcher
            BackHandler { left++ }
            InboxTheme { SettingsScreen(twoRows, words, true) }
        }
        compose.onNodeWithText("Other").performClick()
        compose.runOnIdle { back.onBackPressed() }
        compose.runOnIdle { assertEquals(1, left) }
        compose.onNodeWithText("other screen").assertExists()
    }

    @Test @Config(qualifiers = "en-w900dp-h700dp")
    fun whatOnePageRemembersIsNotDrawnOnAnother() {
        val counting = { id: String, title: String ->
            SettingsRow(id, title, null, null) {
                var count by remember { mutableIntStateOf(0) }
                Text("$id pressed $count", Modifier.clickable { count++ })
            }
        }
        show(listOf(SettingsSection(SettingsGroup.INPUT, listOf(counting("voice", "Voice input"), counting("other", "Other")))))
        compose.onNodeWithText("voice pressed 0").performClick()
        compose.onNodeWithText("voice pressed 1").assertExists()
        compose.onNodeWithText("Other").performClick()
        compose.onNodeWithText("other pressed 0").assertExists()
    }

    @Test fun theWordsAreTheWebsInBothLanguages() {
        assertEquals("Settings", words.text("back"))
        assertEquals("設定", SettingsWords.forLanguage("ja").text("back"))
        SettingsGroup.entries.forEach { group ->
            assertTrue(words.group(group).isNotEmpty())
            assertTrue(SettingsWords.forLanguage("ja").group(group).isNotEmpty())
        }
    }
}
