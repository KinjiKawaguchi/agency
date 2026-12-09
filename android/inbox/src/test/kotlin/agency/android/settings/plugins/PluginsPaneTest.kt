package agency.android.settings.plugins

import agency.android.client.organization.*
import agency.android.client.organization.plugins.PluginEntry
import agency.android.client.organization.plugins.PluginKey
import agency.android.client.organization.plugins.UnitRef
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
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PluginsPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private val pressed = mutableListOf<Pair<String, Boolean>>()
    private fun entry(id: String, isOn: Boolean, attached: List<UnitRef> = emptyList(), keys: List<PluginKey>? = emptyList()) = PluginEntry(id, "Plugin $id", "reads $id", isOn, attached, true, keys)
    private val noNames: () -> Organizations? = { null }

    /** The names are read off the main thread, so the text is there some time after the screen is idle: wait for it, not for idleness. */
    private fun waitFor(text: String) = compose.waitUntil(5000) { compose.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    private fun show(plugins: List<PluginEntry>, pending: Map<String, Boolean> = emptyMap(), failed: Map<String, SwitchFailure> = emptyMap(), load: () -> Organizations? = noNames) =
        compose.setContent { InboxTheme { PluginsPane(plugins, pending, failed, { id, on -> pressed += id to on }, load, words) } }

    @Test fun theOnesThatAreOnComeFirstThenTheOnesThatCanBeTurnedOnEachWithItsNameWhatItReadsAndItsSwitch() {
        show(listOf(entry("a", true), entry("b", false), entry("c", true)))
        compose.onNodeWithText("On").assertExists()
        compose.onNodeWithText("Can be turned on").assertExists()
        compose.onNodeWithText("Plugin a").assertExists()
        compose.onNodeWithText("reads b").assertExists()
        compose.onNodeWithTag("plugin-switch-a").assertTextEquals("Turn off Plugin a")
        compose.onNodeWithTag("plugin-switch-b").assertTextEquals("Turn on Plugin b")
        val tops = listOf("a", "c", "b").map { compose.onNodeWithTag("plugin-$it").fetchSemanticsNode().boundsInRoot.top }
        assertEquals(tops.sorted(), tops)
        compose.onNodeWithText("To attach a plugin to a unit, open the unit’s State on the org screen.").assertExists()
    }

    @Test fun theSecondHeadingWaitsForAPluginThatIsOff() {
        show(listOf(entry("a", true)))
        compose.onNodeWithText("Can be turned on").assertDoesNotExist()
        compose.onNodeWithTag("plugins-none-on").assertDoesNotExist()
    }

    @Test fun theFirstHeadingSaysWhenNoneIsOn() {
        show(listOf(entry("b", false)))
        compose.onNodeWithTag("plugins-none-on").assertExists()
        compose.onNodeWithText("None.").assertExists()
        compose.onNodeWithText("Can be turned on").assertExists()
    }

    @Test fun aSwitchIsPressedForTheOtherStateThanTheOneItHas() {
        show(listOf(entry("a", true), entry("b", false)))
        compose.onNodeWithTag("plugin-switch-a").performClick()
        compose.onNodeWithTag("plugin-switch-b").performClick()
        assertEquals(listOf("a" to false, "b" to true), pressed)
    }

    @Test fun aSwitchThatIsOutSaysSoAndIsNotPressedAgain() {
        show(listOf(entry("a", true), entry("b", false)), pending = mapOf("a" to false, "b" to true))
        compose.onNodeWithTag("plugin-switch-a").assertTextEquals("Turning off").assertIsNotEnabled()
        compose.onNodeWithTag("plugin-switch-b").assertTextEquals("Turning on").assertIsNotEnabled()
        compose.onNodeWithTag("plugin-switch-a").performClick()
        assertTrue(pressed.isEmpty())
    }

    @Test fun aFailureSaysItsKindInTheAgreedWordsAndNeverTheNodesOwn() {
        show(listOf(entry("a", true), entry("b", true), entry("c", true)),
            failed = mapOf("a" to SwitchFailure.REFUSED, "b" to SwitchFailure.UNREACHABLE, "c" to SwitchFailure.COULD_NOT_ANSWER))
        compose.onNodeWithText("Could not switch it. The node did not accept it.").assertExists()
        compose.onNodeWithText("Could not switch it. The node cannot be reached.").assertExists()
        compose.onNodeWithText("Could not switch it. The node could not answer just now.").assertExists()
    }

    @Test fun theKeysAreNamedBySetOrNotSetNothingForNoneAndThatTheyCouldNotBeReadWhereTheNodeCouldNotTell() {
        show(listOf(entry("a", true, keys = listOf(PluginKey("GITHUB_TOKEN", true), PluginKey("OTHER", false))), entry("b", true, keys = emptyList()), entry("c", true, keys = null)))
        compose.onNodeWithText("Keys it uses: GITHUB_TOKEN (set), OTHER (not set)").assertExists()
        compose.onAllNodesWithText("Keys it uses", substring = true).assertCountEquals(1)
        compose.onAllNodesWithText("Its keys could not be read").assertCountEquals(1)
    }

    private class Orgs(private val units: Map<String, String>) : Organizations {
        override val account = "owner"
        override val isGuest = false
        override val organizations = listOf(OrganizationRef("acme", "Acme"), OrganizationRef("globex", "Globex"))
        override fun chart(org: String) = ChartRead.Ready(OrganizationChart(org, org, 1, 2, null, null,
            units.map { (id, label) -> ChartUnit(id, label, null, null, null, ChartHolds(0, 0), null, null) }, emptyList()))
    }

    @Test fun whereAPluginIsAttachedIsNamedByTheUnitsNameWhileItIsOnAndNeverWhileItIsOff() {
        show(listOf(entry("a", true, listOf(UnitRef("acme", "app"), UnitRef("acme", "site"))), entry("b", false, listOf(UnitRef("acme", "app")))), load = { Orgs(mapOf("app" to "Application", "site" to "Website")) })
        waitFor("reads a · Attached to: Application, Website")
        compose.onNodeWithText("reads a · Attached to: Application, Website").assertExists()
        compose.onNodeWithText("reads b").assertExists()
    }

    @Test fun theOrgsNameComesBeforeTheUnitOnlyWhereTheAttachmentsAreInMoreThanOneOrg() {
        show(listOf(entry("a", true, listOf(UnitRef("acme", "app"), UnitRef("globex", "app")))), load = { Orgs(mapOf("app" to "Application")) })
        waitFor("reads a · Attached to: Acme / Application, Globex / Application")
        compose.onNodeWithText("reads a · Attached to: Acme / Application, Globex / Application").assertExists()
    }

    @Test fun aUnitIsDrawnByItsIdBeforeTheChartIsReadAndWhereItCouldNotBeRead() {
        show(listOf(entry("a", true, listOf(UnitRef("acme", "app")))))
        compose.waitForIdle()
        compose.onNodeWithText("reads a · Attached to: app").assertExists()
    }
}
