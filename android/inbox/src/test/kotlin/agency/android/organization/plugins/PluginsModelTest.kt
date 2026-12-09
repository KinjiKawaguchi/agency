package agency.android.organization.plugins

import agency.android.client.inbox.explanation.Part
import agency.android.client.organization.plugins.*
import org.junit.Assert.assertEquals
import org.junit.Test

class PluginsModelTest {
    private fun panel(state: PanelState = PanelState.OK, unit: String = "app", parts: List<Part> = listOf(Part.Text(null, "Fine")), rules: List<PanelRule> = emptyList()) =
        PluginPanel("maintenance", "Maintenance", "alerts", unit, 3600, state, parts, rules)

    @Test fun anIntervalIsSaidInTheUnitThatSaysItExactly() {
        assertEquals(Every(EveryUnit.DAYS, 2), everyOf(172_800))
        assertEquals(Every(EveryUnit.HOURS, 1), everyOf(3_600))
        assertEquals(Every(EveryUnit.HOURS, 36), everyOf(129_600))
        assertEquals(Every(EveryUnit.MINUTES, 90), everyOf(5_400))
        assertEquals(Every(EveryUnit.SECONDS, 90_061), everyOf(90_061))
        assertEquals(Every(EveryUnit.SECONDS, 59), everyOf(59))
    }

    @Test fun aPanelAttachedAboveTheUnitIsAReferenceAndOneAttachedToIt() {
        assertEquals(true, isReference(panel(unit = "product"), "app"))
        assertEquals(false, isReference(panel(unit = "app"), "app"))
    }

    @Test fun onlyACurrentAnswersPartsAreShown() {
        assertEquals(listOf<Part>(Part.Text(null, "Fine")), shownParts(panel(PanelState.OK)))
        for (state in listOf(PanelState.WAITING, PanelState.STALE, PanelState.UNREADABLE)) assertEquals(state.name, emptyList<Part>(), shownParts(panel(state)))
    }

    @Test fun theRulesAreNamedInTheOrderTheNodeGaveThem() {
        val rules = listOf(PanelRule("a", "No alert", RuleState.KEPT), PanelRule("b", "Updated this week", RuleState.BROKEN))
        assertEquals(listOf("No alert", "Updated this week"), ruleLabels(rules))
    }
}
