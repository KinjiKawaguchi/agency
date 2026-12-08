package agency.android.organization.plugins

import agency.android.client.inbox.explanation.CellTone
import agency.android.client.inbox.explanation.Part
import agency.android.client.inbox.explanation.Tone
import agency.android.client.node.Failure
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import agency.android.organization.member.memberChart
import agency.android.inbox.item.explanation.ExplanationText
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What a unit's 状態 tab draws of the plugin panels the node gives. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PluginPanelsTest {
    @get:Rule val compose = createComposeRule()
    private val chart = memberChart()

    private fun panel(id: String = "maintenance", label: String = "Maintenance", unit: String = "App", every: Long = 3600, state: PanelState = PanelState.OK,
        parts: List<Part> = listOf(Part.Text(null, "Nothing to do")), rules: List<PanelRule> = emptyList()) =
        PluginPanel(id, label, "alerts", unit, every, state, parts, rules)

    private fun show(read: PluginsRead?, unit: String = "App") = compose.setContent {
        InboxTheme { PluginPanels(chart, unit, read?.let { Reading.Complete(it) } ?: Reading.Loading, OrganizationWords.forLanguage("en")) }
    }

    private fun ready(vararg panels: PluginPanel) = PluginsRead.Ready(UnitPanels("acme", "App", panels.toList()))

    @Test fun aPanelSaysItsNameWhatItReadsHowOftenAndItsRulesAndItsBody() {
        show(ready(panel(rules = listOf(PanelRule("a", "No alert", RuleState.KEPT), PanelRule("b", "Updated this week", RuleState.BROKEN)))))
        compose.onNodeWithText("Maintenance").assertExists()
        compose.onNodeWithText("Plugin · alerts · every hour").assertExists()
        compose.onNodeWithText("Rules to keep: No alert; Updated this week.").assertExists()
        compose.onNodeWithText("Nothing to do").assertExists()
    }

    @Test fun aPanelAttachedToAUnitAboveSaysWhereItIsAttachedAndOneOnTheUnitDoesNot() {
        show(ready(panel(id = "above", label = "Above", unit = "Product"), panel(id = "own", label = "Own", unit = "App")))
        compose.onNodeWithText("Plugin · alerts · every hour · Attached to Product").assertExists()
        compose.onNodeWithText("Plugin · alerts · every hour").assertExists()
    }

    @Test fun theIntervalIsSaidInTheRightUnitAndNumber() {
        show(ready(panel(id = "a", every = 86_400), panel(id = "b", every = 172_800), panel(id = "c", every = 90), panel(id = "d", every = 45)))
        for (said in listOf("every day", "every 2 days", "every 90 s", "every 45 s")) compose.onNodeWithText("Plugin · alerts · $said", substring = false).assertExists()
    }

    @Test fun aPanelThatIsNotCurrentDrawsNoPartsAndSaysItCannotBeRead() {
        show(ready(panel(id = "stale", state = PanelState.STALE), panel(id = "gone", state = PanelState.UNREADABLE)))
        compose.onNodeWithTag("plugin-unread-stale").assertExists()
        compose.onNodeWithTag("plugin-unread-gone").assertExists()
        compose.onAllNodesWithText("Nothing to do").assertCountEquals(0)
    }

    @Test fun aPanelWaitingForItsFirstReadHasABarInPlaceOfItsBody() {
        show(ready(panel(state = PanelState.WAITING)))
        compose.onNodeWithTag("plugin-loading-maintenance").assertExists()
        compose.onAllNodesWithText("Nothing to do").assertCountEquals(0)
    }

    @Test fun nothingIsDrawnWhileTheReadIsAskedOrForAViewerWhoHasNoneOrAnswerWithNoPanel() {
        for (read in listOf(null, PluginsRead.Denied, ready())) {
            show(read)
            compose.onNodeWithTag("plugin-panels").assertDoesNotExist()
            compose.onNodeWithTag("plugins-unread").assertDoesNotExist()
        }
    }

    @Test fun aReadThatFailedSaysItCannotBeReadAndNeverThatThereAreNoPlugins() {
        show(PluginsRead.Failed(Failure.TRANSPORT))
        compose.onNodeWithTag("plugins-unread").assertExists()
        compose.onNodeWithText("Cannot be read").assertExists()
    }

    private class Opened : UriHandler {
        val addresses = mutableListOf<String>()
        override fun openUri(uri: String) { addresses += uri }
    }

    @Test fun anAddressInAPluginsWordsIsNotALink() {
        val opened = Opened()
        compose.setContent {
            CompositionLocalProvider(LocalUriHandler provides opened) {
                InboxTheme {
                    PluginPanels(chart, "App", Reading.Complete(ready(panel(parts = listOf(Part.Text(null, "https://example.com/x"))))), OrganizationWords.forLanguage("en"))
                }
            }
        }
        compose.onNodeWithText("https://example.com/x").performClick()
        assertEquals(emptyList<String>(), opened.addresses)
    }

    @Test fun theSameAddressInAnExplanationIsALink() {
        val opened = Opened()
        compose.setContent { CompositionLocalProvider(LocalUriHandler provides opened) { InboxTheme { ExplanationText("https://example.com/x") } } }
        compose.onNodeWithText("https://example.com/x").performClick()
        assertEquals(listOf("https://example.com/x"), opened.addresses)
    }

    @Test fun aWarnedCellAndATextAreToldNotByColourAlone() {
        val table = Part.Table("Repos", listOf("Repo", "Alerts"), listOf(listOf("a", "0"), listOf("b", "3")), null, listOf(CellTone(1, 1, Tone.WARN)))
        show(ready(panel(parts = listOf(Part.Text(null, "Watch this", Tone.WARN), table))))
        compose.onNodeWithText("Watch this").assertExists()
        compose.onNodeWithText("3").assertExists()
        compose.onNodeWithText("0").assertExists()
    }
}
