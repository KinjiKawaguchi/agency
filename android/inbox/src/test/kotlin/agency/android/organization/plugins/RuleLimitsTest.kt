package agency.android.organization.plugins

import agency.android.client.organization.plugins.*
import agency.android.organization.OrganizationWords
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Test

/** A rule's limit as the settings sheet holds it: which rules have a field, what a field starts on, what a text stands for, and what is sent. */
class RuleLimitsTest {
    private val words = OrganizationWords.forLanguage("ja")
    private fun rule(id: String, unit: RuleUnit = RuleUnit.COUNT, kind: RuleKind = RuleKind.AT_MOST, limit: String? = null) =
        PanelRule(id, "Rule $id", RuleState.KEPT, unit, null, limit, null, kind)
    private fun held(vararg limits: PluginLimit) = HeldAttachment(3600, emptyList(), limits.toList(), JsonObject(emptyMap()))
    private fun field(unit: RuleUnit, own: String? = null) = limitFields(listOf(rule("r", unit)), own?.let { held(PluginLimit("r", it)) } ?: held(), words).single()
    private fun read(unit: RuleUnit, text: String) = typedLimit(field(unit), text, words)
    private fun value(limit: String) = TypedLimit.Value(limit)
    private fun problem(name: String) = TypedLimit.Problem("plugins.limits.problems.$name")

    @Test fun onlyARuleOfAKindAndAUnitThisAppKnowsHasAField() {
        val rules = listOf(rule("a"), rule("b", kind = RuleKind.OTHER), rule("c", RuleUnit.OTHER), rule("d", RuleUnit.PERCENT, RuleKind.AT_LEAST))
        assertEquals(listOf("a", "d"), limitFields(rules, held(), words).map { it.rule.rule })
    }

    @Test fun aFieldStartsOnTheOwnersOwnLimitAndNeverOnTheOneInForce() {
        val fields = limitFields(listOf(rule("own", limit = "7"), rule("standing", limit = "3")), held(PluginLimit("own", "7")), words)
        assertEquals(listOf("7" to "7", null to ""), fields.map { it.own to it.opened })
    }

    @Test fun aDurationIsWrittenInTheWordsTheFieldReadsBack() {
        for ((seconds, text) in listOf("172800" to "2日", "5400" to "1時間 30分", "90" to "1.5分", "0" to "0分")) {
            assertEquals(seconds, text, fieldText(RuleUnit.SECONDS, seconds, words))
            assertEquals(seconds, value(seconds), read(RuleUnit.SECONDS, text))
        }
    }

    @Test fun aFieldLeftAsItWasSendsTheHeldLimitByteForByte() {
        // One second is written as a rounded part of a minute, which would not read back as one.
        val one = field(RuleUnit.SECONDS, "1")
        assertEquals(value("1"), typedLimit(one, one.opened, words))
        assertEquals(TypedLimit.None, typedLimit(field(RuleUnit.COUNT), "", words))
    }

    @Test fun aFigureIsReadInTheNodesOneForm() {
        assertEquals(value("7"), read(RuleUnit.COUNT, " ００７ "))
        assertEquals(value("41.5"), read(RuleUnit.PERCENT, "41.50"))
        assertEquals(value("0.000001"), read(RuleUnit.RATIO, "0．000001"))
        assertEquals(value("0"), read(RuleUnit.RATIO, "0.0"))
        assertEquals(TypedLimit.None, read(RuleUnit.COUNT, "  "))
    }

    @Test fun aTextTheNodeWouldNotTakeSaysWhy() {
        for (text in listOf("-1", "1e3", "1,000", "1.", ".5", "many")) assertEquals(text, problem("notANumber"), read(RuleUnit.RATIO, text))
        assertEquals(problem("notWhole"), read(RuleUnit.COUNT, "7.0"))
        assertEquals(problem("outOfRange"), read(RuleUnit.COUNT, "1234567890123456"))
        assertEquals(problem("outOfRange"), read(RuleUnit.RATIO, "0.1234567"))
        for (text in listOf("-2日", "2", "two days")) assertEquals(text, TypedLimit.Problem("goal.edit.valueDuration"), read(RuleUnit.SECONDS, text))
    }

    @Test fun theLimitsKeepTheirPlacesAndOnesWithoutAFieldStayAsHeld() {
        val limits = listOf(PluginLimit("a", "1"), PluginLimit("b", "2"), PluginLimit("unknown", "9"), PluginLimit("e", "5"))
        val typed = mapOf("a" to value("4"), "b" to TypedLimit.None, "c" to value("3"), "d" to TypedLimit.None, "e" to problem("notWhole"))
        assertEquals(listOf(PluginLimit("a", "4"), PluginLimit("unknown", "9"), PluginLimit("e", "5"), PluginLimit("c", "3")), limitsToSend(limits, typed))
    }
}
