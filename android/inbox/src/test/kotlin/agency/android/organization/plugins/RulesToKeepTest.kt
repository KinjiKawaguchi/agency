package agency.android.organization.plugins

import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import agency.android.organization.goal.UnitGoalPanel
import agency.android.organization.member.memberChart
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The rules of a unit's plugins on its 目標 tab: where each stands as the node says, the figures it gave as the node wrote them, and what breaks it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class RulesToKeepTest {
    @get:Rule val compose = createComposeRule()
    private val words = OrganizationWords.forLanguage("en")

    private fun rule(id: String, state: RuleState = RuleState.KEPT, unit: RuleUnit = RuleUnit.COUNT, measure: String? = null, limit: String? = null, beyond: Beyond? = null,
        kind: RuleKind = RuleKind.AT_MOST) = PanelRule(id, "Rule $id", state, unit, measure, limit, beyond, kind)

    private fun panel(id: String, unit: String = "App", vararg rules: PanelRule, label: String = "Plugin $id") =
        PluginPanel(id, label, "alerts", unit, 3600, PanelState.OK, emptyList(), rules.toList())

    private fun ready(vararg panels: PluginPanel) = Reading.Complete(PluginsRead.Ready(UnitPanels("acme", "App", panels.toList())))

    @Test fun theRulesAreTheNodesInOrderTheNearestAttachmentFirstAndEachSaysWhereItsPluginIsAttached() {
        val panels = listOf(panel("own", "App", rule("a"), rule("b")), panel("above", "Product", rule("c")))
        val rules = rulesToKeep(panels, "App")
        assertEquals(listOf("a", "b", "c"), rules.map { it.rule.rule })
        assertEquals(listOf(false, false, true), rules.map { it.isReference })
        assertEquals(listOf("App", "App", "Product"), rules.map { it.attachedTo })
    }

    @Test fun theFiguresAreTheMeasureAndTheLimitAsTheNodeWroteThemAndARuleThatIsOffSaysItHasNoLimit() {
        assertEquals(listOf("Now 3", "Limit 5"), figuresOf(rule("a", measure = "3", limit = "5"), words))
        assertEquals(listOf("Limit 5"), figuresOf(rule("a", limit = "5"), words))
        assertEquals(listOf("Now 3"), figuresOf(rule("a", measure = "3"), words))
        assertEquals(emptyList<String>(), figuresOf(rule("a"), words))
        assertEquals(listOf("No limit"), figuresOf(rule("a", RuleState.OFF), words))
        assertEquals(listOf("Now 3", "No limit"), figuresOf(rule("a", RuleState.OFF, measure = "3"), words))
        assertEquals(listOf("Limit 5"), figuresOf(rule("a", RuleState.OFF, limit = "5"), words))
    }

    @Test fun theLimitOfAMaximumIsALimitAndTheLimitOfAMinimumIsAMinimumInBothLanguages() {
        val ja = OrganizationWords.forLanguage("ja")
        assertEquals(listOf("Now 18", "Limit 10"), figuresOf(rule("a", measure = "18", limit = "10", kind = RuleKind.AT_MOST), words))
        assertEquals(listOf("Now 18", "Minimum 10"), figuresOf(rule("a", measure = "18", limit = "10", kind = RuleKind.AT_LEAST), words))
        assertEquals(listOf("いま 18 件", "上限 10 件"), figuresOf(rule("a", measure = "18", limit = "10", kind = RuleKind.AT_MOST), ja))
        assertEquals(listOf("いま 18 件", "下限 10 件"), figuresOf(rule("a", measure = "18", limit = "10", kind = RuleKind.AT_LEAST), ja))
        assertEquals(listOf("No minimum"), figuresOf(rule("a", RuleState.OFF, kind = RuleKind.AT_LEAST), words))
        assertEquals(listOf("下限がありません"), figuresOf(rule("a", RuleState.OFF, kind = RuleKind.AT_LEAST), ja))
        assertEquals(listOf("上限がありません"), figuresOf(rule("a", RuleState.OFF, kind = RuleKind.AT_MOST), ja))
    }

    @Test fun aKindThisClientDoesNotKnowShowsNoLimitForItsDirectionIsNotKnown() {
        assertEquals(listOf("Now 3"), figuresOf(rule("a", measure = "3", limit = "5", kind = RuleKind.OTHER), words))
        assertEquals(listOf("Now 3"), figuresOf(rule("a", RuleState.OFF, measure = "3", kind = RuleKind.OTHER), words))
    }

    @Test fun aFigureIsTheNodesStringInItsUnitAndNeverAnotherNumber() {
        assertEquals("12.5", figureText(RuleUnit.COUNT, "12.5", words))
        assertEquals("123456789012345", figureText(RuleUnit.COUNT, "123456789012345", words))
        assertEquals("12.25%", figureText(RuleUnit.PERCENT, "12.25", words))
        assertEquals("0.8", figureText(RuleUnit.RATIO, "0.8", words))
        assertEquals("-3", figureText(RuleUnit.COUNT, "-3", words))
        assertEquals("45 s", figureText(RuleUnit.SECONDS, "45", words))
        assertEquals("59 s", figureText(RuleUnit.SECONDS, "59", words))
        for (seconds in listOf(60L, 61L, 100L, 3599L)) {
            assertEquals(agency.android.organization.tasks.progress.formatDuration(seconds, words), figureText(RuleUnit.SECONDS, seconds.toString(), words))
        }
        assertNotEquals("60 s", figureText(RuleUnit.SECONDS, "60", words))
        assertEquals("1.5 s", figureText(RuleUnit.SECONDS, "1.5", words))
        assertEquals(agency.android.organization.tasks.progress.formatDuration(7200, words), figureText(RuleUnit.SECONDS, "7200", words))
    }

    @Test fun theNamesThatBreakARuleAreDrawnOnlyForABrokenRuleThatHasSome() {
        val beyond = Beyond(7, listOf("a", "b"))
        val broken = rulesToKeep(listOf(panel("p", "App", rule("r", RuleState.BROKEN, beyond = beyond))), "App").single()
        assertEquals(beyond, beyondOf(broken))
        for (state in listOf(RuleState.KEPT, RuleState.OFF, RuleState.UNKNOWN)) {
            assertNull(state.name, beyondOf(rulesToKeep(listOf(panel("p", "App", rule("r", state, beyond = beyond))), "App").single()))
        }
        assertNull(beyondOf(rulesToKeep(listOf(panel("p", "App", rule("r", RuleState.BROKEN, beyond = Beyond(3, emptyList())))), "App").single()))
        assertNull(beyondOf(rulesToKeep(listOf(panel("p", "App", rule("r", RuleState.BROKEN))), "App").single()))
    }

    @Test fun theGoalTabDrawsTheRulesWithTheirStatesAndTheCountOfWhatBreaksThem() {
        compose.setContent {
            InboxTheme {
                UnitGoalPanel(memberChart(), "App", ready(
                    panel("own", "App", rule("kept", measure = "0", limit = "0"), rule("broken", RuleState.BROKEN, measure = "3", limit = "0", beyond = Beyond(12, listOf("web", "node"))),
                        rule("off", RuleState.OFF), rule("unknown", RuleState.UNKNOWN)),
                    panel("above", "Product", rule("c"), label = "Above")))
            }
        }
        compose.onNodeWithText("Rules to keep").assertExists()
        compose.onNodeWithTag("rule-state-own-kept").assertTextEquals("Kept")
        compose.onNodeWithTag("rule-state-own-broken").assertTextEquals("12 in all")
        compose.onNodeWithTag("rule-beyond-own-broken").assertTextEquals("Not kept: web, node")
        compose.onNodeWithTag("rule-state-own-off").assertTextEquals("No limit set")
        compose.onNodeWithTag("rule-state-own-unknown").assertTextEquals("Not read")
        compose.onNodeWithText("Plugin own · Now 3 · Limit 0").assertExists()
        compose.onNodeWithText("Above · Attached to Product").assertExists()
    }

    @Test fun aUnitWithNoTargetSaysThatItsRulesAreWhatItKeepsTo() {
        compose.setContent { InboxTheme { UnitGoalPanel(memberChart(), "App", ready(panel("own", "App", rule("a")))) } }
        compose.onNodeWithTag("rules-scope").assertExists()
    }

    @Test fun nothingIsDrawnWhileThePanelsAreAskedOrForAViewerWhoHasNoneOrWhenTheyFailed() {
        compose.setContent { InboxTheme { UnitGoalPanel(memberChart(), "App", Reading.Loading) } }
        compose.onNodeWithTag("rules-to-keep").assertDoesNotExist()
    }

    @Test fun aReadThatFailedOrWasRefusedDrawsNoRules() {
        for (answer in listOf(PluginsRead.Denied, PluginsRead.Failed(agency.android.client.node.Failure.TRANSPORT), PluginsRead.Ready(UnitPanels("acme", "App", emptyList())))) {
            assertEquals(emptyList<RuleToKeep>(), rulesOfReading(Reading.Complete(answer), "App"))
        }
        assertEquals(emptyList<RuleToKeep>(), rulesOfReading(null, "App"))
    }
}
