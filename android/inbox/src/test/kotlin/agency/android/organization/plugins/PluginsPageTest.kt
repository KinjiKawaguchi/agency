package agency.android.organization.plugins

import agency.android.client.organization.UnitPageReads
import agency.android.client.organization.plugins.*
import agency.android.client.organization.state.*
import agency.android.inbox.InboxTheme
import agency.android.organization.member.memberChart
import agency.android.organization.state.UnitPageRoute
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The unit page asks for its plugin panels in the language of the screen and draws them on the 状態 tab. */
@RunWith(RobolectricTestRunner::class)
class PluginsPageTest {
    @get:Rule val compose = createComposeRule()

    private val states = object : UnitStates {
        override fun waiting(org: String, team: String) = UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?) = UnitRead.Denied
        override fun agents(org: String, team: String) = UnitRead.Ready(emptyList<AgentState>())
        override fun activity(org: String, team: String, since: String) = UnitRead.Unavailable
    }

    private class Source : UnitPlugins {
        val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
        override fun read(org: String, unit: String, lang: String): PluginsRead {
            asked += "$org/$unit/$lang"
            return PluginsRead.Ready(UnitPanels(org, unit, listOf(PluginPanel("maintenance", "Maintenance", "alerts", unit, 3600, PanelState.OK, emptyList(), emptyList()))))
        }
    }

    private fun open(source: Source) = compose.setContent {
        InboxTheme { UnitPageRoute(memberChart(), "App", UnitPageReads(states, plugins = source), true, EmptyCoroutineContext) {} }
    }

    @Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
    @Test fun theEnglishScreenAsksInEnglishAndDrawsThePanel() {
        val source = Source()
        open(source)
        compose.waitForIdle()
        assertEquals(listOf("acme/App/en"), source.asked)
        compose.onNodeWithText("Maintenance").assertExists()
    }

    @Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
    @Test fun theGoalTabDrawsTheRulesOfThePanelsTheStateTabReadAndAsksNothingMore() {
        val source = object : UnitPlugins {
            val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
            override fun read(org: String, unit: String, lang: String): PluginsRead {
                asked += "$org/$unit/$lang"
                return PluginsRead.Ready(UnitPanels(org, unit, listOf(PluginPanel("maintenance", "Maintenance", "alerts", unit, 3600, PanelState.OK, emptyList(),
                    listOf(PanelRule("alerts", "No alert", RuleState.BROKEN, RuleUnit.COUNT, "3", "0", Beyond(3, listOf("web"))))))))
            }
        }
        compose.setContent { InboxTheme { UnitPageRoute(memberChart(), "App", UnitPageReads(states, plugins = source), true, EmptyCoroutineContext) {} } }
        compose.waitForIdle()
        compose.onNodeWithText("Targets").performClick()
        compose.waitForIdle()
        compose.onNodeWithTag("rules-to-keep").assertExists()
        compose.onNodeWithTag("rule-state-maintenance-alerts").assertTextEquals("3 in all")
        assertEquals(listOf("acme/App/en"), source.asked)
        // While the goal tab is the one shown the panels its rules come from are read again, as they are on the state tab.
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitForIdle()
        assertEquals(listOf("acme/App/en", "acme/App/en"), source.asked)
    }

    @Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
    @Test fun theJapaneseScreenAsksInJapanese() {
        val source = Source()
        open(source)
        compose.waitForIdle()
        assertEquals(listOf("acme/App/ja"), source.asked)
    }

    @Config(sdk = [35], qualifiers = "fr-w390dp-h844dp")
    @Test fun aScreenInAnotherLanguageAsksInEnglishAsTheNodeDoes() {
        val source = Source()
        open(source)
        compose.waitForIdle()
        assertEquals(listOf("acme/App/en"), source.asked)
    }
}
