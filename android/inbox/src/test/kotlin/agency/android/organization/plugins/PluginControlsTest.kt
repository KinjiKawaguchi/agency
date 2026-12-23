package agency.android.organization.plugins

import agency.android.client.node.Failure
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import agency.android.organization.member.memberChart
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What the owner is given to change a unit's plugins, and what each press sends and says. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PluginControlsTest {
    @get:Rule val compose = createComposeRule()
    private val held = HeldAttachment(3600, listOf("mark", "notify"), listOf(PluginLimit("alerts", "0")), buildJsonObject { put("window", 7) })

    private fun panel(plugin: String = "maintenance", label: String = "Maintenance", unit: String = "App", held: HeldAttachment? = this.held) =
        PluginPanel(plugin, label, "alerts", unit, 3600, PanelState.OK, emptyList(), emptyList(), held)

    private class Node(var panels: List<PluginPanel>, var specs: List<PluginSpec>) {
        val sent = java.util.Collections.synchronizedList(mutableListOf<String>())
        val bodies = java.util.Collections.synchronizedList(mutableListOf<AttachInput>())
        var write: PluginWrite = PluginWrite.Done(Attached("maintenance", 3600))
        var ended = 0
        var takesActions = false
        val plugins = UnitPlugins { org, unit, _ -> PluginsRead.Ready(UnitPanels(org, unit, panels)) }
        val specSource = UnitPluginSpecs { SpecsRead.Ready(specs) }
        val writes = object : UnitPluginWrites {
            override val offersRuleActions get() = takesActions
            override fun attach(org: String, unit: String, plugin: String, input: AttachInput): PluginWrite { sent += "PUT $plugin"; bodies += input; return write }
            override fun detach(org: String, unit: String, plugin: String): PluginWrite { sent += "DELETE $plugin"; return write }
        }
    }

    private fun spec(id: String, label: String = id, attachable: Boolean = true, attachedTo: List<UnitRef> = emptyList()) = PluginSpec(id, label, "what $id reads", attachable, attachedTo)

    private fun show(node: Node) = compose.setContent {
        InboxTheme { Host(node) }
    }

    @Composable private fun Host(node: Node) {
        val scope = rememberCoroutineScope()
        val controls = remember { PluginControls(PluginActions(PluginWriter("acme", "App", "en", node.plugins, node.specSource, node.writes), scope, EmptyCoroutineContext) { node.ended++ }, node.specs, node.panels) }
        PluginPanels(memberChart(), "App", Reading.Complete(PluginsRead.Ready(UnitPanels("acme", "App", node.panels))), OrganizationWords.forLanguage("en"), controls)
    }

    @Test fun onlyAPanelAttachedToTheUnitAndGivenBackWholeHasSettingsAndDetach() {
        show(Node(listOf(panel("own"), panel("above", unit = "Product"), panel("bare", held = null)), emptyList()))
        compose.onNodeWithTag("plugin-settings-own").assertExists()
        compose.onNodeWithTag("plugin-detach-own").assertExists()
        for (id in listOf("above", "bare")) {
            compose.onNodeWithTag("plugin-settings-$id").assertDoesNotExist()
            compose.onNodeWithTag("plugin-detach-$id").assertDoesNotExist()
        }
    }

    @Test fun theAddIsOfferedOnlyWhereAPluginCanBeAttachedAndAloneWhenThereIsNoPanel() {
        show(Node(emptyList(), listOf(spec("typed", attachable = false))))
        compose.onNodeWithTag("plugin-add").assertDoesNotExist()
    }

    @Test fun theAddIsOfferedAloneWhenThereIsNoPanel() {
        show(Node(emptyList(), listOf(spec("a"))))
        compose.onNodeWithTag("plugin-add").assertExists()
        compose.onNodeWithText("Add a plugin").assertExists()
    }

    @Test fun anAddListsTheAttachablePluginsAndOneAttachedAlreadyCannotBeChosen() {
        val node = Node(listOf(panel("taken")), listOf(spec("taken", "Taken"), spec("free", "Free"), spec("typed", "Typed", attachable = false)))
        show(node)
        compose.onNodeWithTag("plugin-add").performClick()
        compose.onNodeWithText("Free").assertExists()
        compose.onNodeWithText("Taken (attached)").assertExists()
        compose.onNodeWithText("Typed").assertDoesNotExist()
        compose.onNodeWithTag("plugin-choice-taken").assertIsNotEnabled()
        compose.onNodeWithTag("plugin-add-submit").assertIsNotEnabled()
        compose.onNodeWithTag("plugin-choice-free").performClick()
        compose.onNodeWithTag("plugin-add-submit").assertIsEnabled().performClick()
        compose.waitForIdle()
        assertEquals(listOf("PUT free"), node.sent)
        assertEquals(listOf(AttachInput()), node.bodies)
        assertEquals("a write that ends is followed by a read of the panels", 1, node.ended)
        compose.onNodeWithTag("plugin-add-sheet").assertDoesNotExist()
    }

    @Test fun anAddThatFailsSaysSoInTheWebsWordsAndStaysOpenForAnotherTry() {
        val node = Node(emptyList(), listOf(spec("free", "Free")))
        node.write = PluginWrite.Refused(409, "too many")
        show(node)
        compose.onNodeWithTag("plugin-add").performClick()
        compose.onNodeWithTag("plugin-choice-free").performClick()
        compose.onNodeWithTag("plugin-add-submit").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("The plugin was not added. The node did not accept it: “too many”").assertExists()
        compose.onNodeWithTag("plugin-add-submit").assertIsEnabled()
        assertEquals(1, node.ended)
    }

    @Test fun aWriteWhoseAnswerDidNotComeSaysItIsNotKnownAndTheSheetStaysOpen() {
        val node = Node(emptyList(), listOf(spec("free", "Free")))
        node.write = PluginWrite.NotKnown
        show(node)
        compose.onNodeWithTag("plugin-add").performClick()
        compose.onNodeWithTag("plugin-choice-free").performClick()
        compose.onNodeWithTag("plugin-add-submit").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("It is not known whether this took effect.").assertExists()
        assertEquals(1, node.ended)
    }

    @Test fun theSettingsSheetOffersTheTwoIntervalsAndTheMarkAndSavesWhatTheAttachmentHeldWithOnlyThoseChanged() {
        val node = Node(listOf(panel()), emptyList())
        show(node)
        compose.onNodeWithTag("plugin-settings-maintenance").performClick()
        compose.onNodeWithText("every hour").assertExists()
        compose.onNodeWithText("every day").assertExists()
        compose.onNodeWithTag("plugin-interval-3600").assertIsSelected()
        compose.onNodeWithTag("plugin-interval-86400").performClick()
        compose.onNodeWithTag("plugin-mark-option").performClick()
        compose.onNodeWithTag("plugin-settings-save").performClick()
        compose.waitForIdle()
        assertEquals(listOf("PUT maintenance"), node.sent)
        assertEquals(AttachInput(86_400, listOf("notify"), held.limits, held.settings), node.bodies.single())
        compose.onNodeWithTag("plugin-settings-sheet").assertDoesNotExist()
    }

    @Test fun aNoticeAndARequestAreOfferedOnlyToANodeThatTakesThem() {
        show(Node(listOf(panel()), emptyList()))
        compose.onNodeWithTag("plugin-settings-maintenance").performClick()
        compose.onNodeWithTag("plugin-mark-option").assertExists()
        for (tag in listOf("plugin-notify-option", "plugin-request-option", "plugin-request-note")) compose.onNodeWithTag(tag).assertDoesNotExist()
    }

    @Test fun aRequestIsOfferedWithWhoSeesItAndBothAreSavedAsChosen() {
        val node = Node(listOf(panel()), emptyList()).apply { takesActions = true }
        show(node)
        compose.onNodeWithTag("plugin-settings-maintenance").performClick()
        compose.onNodeWithTag("plugin-notify-option").performScrollTo().assertIsOn().performClick()
        compose.onNodeWithTag("plugin-request-option").performScrollTo().assertIsOff().performClick()
        compose.onNodeWithTag("plugin-request-note").assertExists()
        compose.onNodeWithTag("plugin-settings-save").performClick()
        compose.waitForIdle()
        assertEquals(listOf("mark", "request"), node.bodies.single().onBroken)
    }

    @Test fun aLimitTypedIsSentAndASaveIsNotOfferedWhileItCannotBeTaken() {
        val rule = PanelRule("alerts", "No alert", RuleState.KEPT, RuleUnit.COUNT, "3", "0")
        val node = Node(listOf(panel().copy(rules = listOf(rule))), emptyList())
        show(node)
        compose.onNodeWithTag("plugin-settings-maintenance").performClick()
        compose.onNodeWithTag("plugin-limit-alerts").performScrollTo().performTextReplacement("7.5")
        compose.onNodeWithTag("plugin-settings-save").assertIsNotEnabled()
        compose.onNodeWithTag("plugin-limit-alerts").performTextReplacement("7")
        compose.onNodeWithTag("plugin-settings-save").assertIsEnabled().performClick()
        compose.waitForIdle()
        assertEquals(listOf(PluginLimit("alerts", "7")), node.bodies.single().limits)
    }

    @Test fun aSaveWhenWhatTheAttachmentHoldsChangedElsewhereIsNotSentAndSaysSo() {
        val node = Node(listOf(panel()), emptyList())
        show(node)
        compose.onNodeWithTag("plugin-settings-maintenance").performClick()
        node.panels = listOf(panel(held = held.copy(limits = emptyList())))
        compose.onNodeWithTag("plugin-settings-save").performClick()
        compose.waitForIdle()
        assertTrue(node.sent.isEmpty())
        compose.onNodeWithText("It was changed somewhere else, so please open it again.").assertExists()
        compose.onNodeWithTag("plugin-settings-sheet").assertExists()
    }

    @Test fun aSaveIsComparedWithWhatTheSheetWasOpenedOnAndNotWithWhatTheNextReadOfThePanelsGave() {
        val node = Node(listOf(panel()), emptyList())
        var shown by androidx.compose.runtime.mutableStateOf(node.panels)
        compose.setContent {
            InboxTheme {
                val scope = rememberCoroutineScope()
                val controls = remember { PluginControls(PluginActions(PluginWriter("acme", "App", "en", node.plugins, node.specSource, node.writes), scope, EmptyCoroutineContext) { node.ended++ }, node.specs, node.panels) }
                PluginPanels(memberChart(), "App", Reading.Complete(PluginsRead.Ready(UnitPanels("acme", "App", shown))), OrganizationWords.forLanguage("en"), controls)
            }
        }
        compose.onNodeWithTag("plugin-settings-maintenance").performClick()
        // Another device changed the limits, and the page's read of the panels has brought that in while the sheet is open: the sheet still holds what it was opened on.
        val elsewhere = listOf(panel(held = held.copy(limits = emptyList())))
        node.panels = elsewhere
        compose.runOnIdle { shown = elsewhere }
        compose.onNodeWithTag("plugin-settings-save").performClick()
        compose.waitForIdle()
        assertTrue(node.sent.isEmpty())
        compose.onNodeWithText("It was changed somewhere else, so please open it again.").assertExists()
    }

    @Test fun aDetachSendsADeleteAndAFailureIsSaidUnderThePanel() {
        val node = Node(listOf(panel()), emptyList())
        node.write = PluginWrite.Failed(Failure.TRANSPORT)
        show(node)
        compose.onNodeWithTag("plugin-detach-maintenance").performClick()
        compose.waitForIdle()
        assertEquals(listOf("DELETE maintenance"), node.sent)
        compose.onNodeWithText("The plugin was not detached. The node cannot be reached. Try again in a moment.").assertExists()
        assertEquals(1, node.ended)
    }
}
