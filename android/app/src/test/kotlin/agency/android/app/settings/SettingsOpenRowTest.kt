package agency.android.app.settings

import agency.android.app.lookOrNotYet
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsGroup
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsScreen
import agency.android.settings.SettingsSection
import agency.android.settings.SettingsWords
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A host that asks for a row to be open gets it once the row is there, and is told when the screen took the ask. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class SettingsOpenRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var sections by mutableStateOf(emptyList<SettingsSection>())
    private var taken = 0

    private fun rowsOf(vararg ids: String) = listOf(SettingsSection(SettingsGroup.SECURITY, ids.map { SettingsRow(it, "Row $it", null, null) {} }))
    private fun isOpen() = compose.onAllNodesWithTag("settings-back").fetchSemanticsNodes().isNotEmpty()

    private fun show(ask: String?) = compose.setContent { InboxTheme { SettingsScreen(sections, words, true, openRow = ask, onRowOpened = { taken++ }) } }

    @Test fun anAskForARowThatIsThereOpensItAndIsTakenOnce() {
        sections = rowsOf("a", "b")
        show("b")
        compose.waitUntil(5_000) { lookOrNotYet { isOpen() } }
        compose.runOnIdle { assertEquals(1, taken) }
    }

    @Test fun anAskForARowThatAppearsLaterOpensItWhenItAppears() {
        show("b")
        compose.runOnIdle { assertEquals(0, taken) }
        compose.runOnIdle { sections = rowsOf("b") }
        compose.waitUntil(5_000) { lookOrNotYet { isOpen() } }
        compose.runOnIdle { assertEquals(1, taken) }
    }

    @Test fun anAskForARowThatIsNotThereIsNotTakenAndOpensNothing() {
        sections = rowsOf("a")
        show("gone")
        compose.onAllNodes(isRoot()).fetchSemanticsNodes()
        compose.runOnIdle { assertEquals(0, taken) }
        assertEquals(false, isOpen())
    }

    @Test fun withoutAnAskNothingIsOpen() {
        sections = rowsOf("a")
        show(null)
        compose.onAllNodes(isRoot()).fetchSemanticsNodes()
        assertEquals(false, isOpen())
        compose.runOnIdle { assertEquals(0, taken) }
    }
}
