package agency.android.app.settings.plugins

import agency.android.client.organization.plugins.PluginEntry
import agency.android.client.organization.plugins.PluginListRead
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.*
import agency.android.settings.plugins.PluginsState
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
class PluginsSettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var retried = 0
    private val switched = mutableListOf<Pair<String, Boolean>>()
    private fun entry(id: String, isOn: Boolean) = PluginEntry(id, "Plugin $id", "reads $id", isOn, emptyList(), true, emptyList())
    private fun state(reading: Reading<PluginListRead, Nothing>) = PluginsState(reading, emptyMap(), emptyMap(), { retried++ }) { id, on -> switched += id to on }
    private fun row(reading: Reading<PluginListRead, Nothing>) = pluginsSettingsRow(state(reading), { null }, words)
    private fun ready(vararg entries: PluginEntry) = Reading.Complete(PluginListRead.Ready(entries.toList()))

    @Test fun aGuestAndANodeThatHasNoneToGiveHaveNoRow() {
        assertNull(pluginsSettingsRow(null, { null }, words))
        assertNull(row(Reading.Complete(PluginListRead.Denied)))
    }

    @Test fun theRowIsNamedAndItsValueIsTheCountOfThePluginsThatAreOnOfAWholeList() {
        val one = row(ready(entry("a", true), entry("b", false), entry("c", true)))!!
        assertEquals("plugins", one.id)
        assertEquals("Plugins", one.title)
        assertEquals("The plugins this node can run. Only the ones that are on run and can be attached to a unit. Turning one off keeps its units and settings.", one.about)
        assertEquals(Reading.Complete("2 on"), one.value)
        assertEquals(Reading.Complete("0 on"), row(ready())!!.value)
    }

    @Test fun aListThatIsReadIsABarAndAFailureSaysItCouldNotBeRead() {
        assertEquals(Reading.Loading, row(Reading.Loading)!!.value)
        assertTrue(row(Reading.Unreadable(listOf(Failure("TRANSPORT"))))!!.value is Reading.Unreadable)
    }

    @Test fun theOpenRowListsThePluginsAndASwitchIsPressedThroughTheState() {
        val shown = row(ready(entry("a", true), entry("b", false)))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(shown))), words, true) } }
        compose.onNodeWithText("Plugins").performClick()
        compose.onNodeWithText("Plugin a").assertExists()
        compose.onNodeWithTag("plugin-switch-b").performClick()
        assertEquals(listOf("b" to true), switched)
    }

    @Test fun anOpenRowOfAFailedReadSaysSoAndReadsAgainOnRequest() {
        val failed = row(Reading.Unreadable(listOf(Failure("TRANSPORT"))))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(failed))), words, true) } }
        compose.onNodeWithText("Plugins").performClick()
        compose.onNodeWithText("Could not be read.").assertExists()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, retried)
    }

    @Test fun anOpenRowWhileTheListIsBeingReadDoesNotSayItFailedAndDrawsNoPlugin() {
        val loading = row(Reading.Loading)!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(loading))), words, true) } }
        compose.onNodeWithText("Plugins").performClick()
        compose.onNodeWithText("Could not be read.").assertDoesNotExist()
        compose.onAllNodesWithTag("plugins-none-on").assertCountEquals(0)
    }
}
