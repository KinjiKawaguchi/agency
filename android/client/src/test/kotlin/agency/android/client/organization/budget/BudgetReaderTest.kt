package agency.android.client.organization.budget

import agency.android.client.node.Failure
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2285: only an answer the node gave whole is a budget to draw; a spend or budget it did not give is never a 0. */
class BudgetReaderTest {
    private val team = """{"weekStart":"2026-11-23","team":{"capUsd":200,"spentUsd":163.2,"state":"warning"},"org":{"spentUsd":311.0,"state":"ok","partial":true}}"""
    private val row = """{"unit":"dev","capUsd":500,"spentUsd":430.25,"state":"warning","givenUsd":600,"exceeded":true}"""
    private val units = """{"org":"acme","weekStart":"2026-11-30","generatedAt":"2026-12-02T10:00:00Z","total":{"spentUsd":604.5,"partial":true},"units":[$row]}"""

    @Test fun theTeamAnswerKeepsWhatTheNodeLeftOut() {
        val f = BudgetFixture(); f.body = team
        val answer = (f.client.team("acme", "app") as BudgetRead.Ready).answer
        assertNull(answer.org.capUsd)
        assertTrue(answer.org.partial)
        assertFalse(answer.team.partial)
    }

    @Test fun aTeamAnswerThatIsNotWhatTheRoutePromisesIsAFailedRead() = refused({ client.team("acme", "app") }, team, mapOf(
        "no week" to team.replace("\"weekStart\":\"2026-11-23\",", ""),
        "a week that is no date" to team.replace("2026-11-23", "2026-11-31"),
        "a week with a time" to team.replace("2026-11-23", "2026-11-23T00:00:00Z"),
        "a week in a five-digit year" to team.replace("2026-11-23", "+12026-11-23"),
        "no spend" to team.replace("\"spentUsd\":163.2,", ""),
        "a spend that is a string" to team.replace("163.2", "\"163.2\""),
        "a spend below 0" to team.replace("163.2", "-1"),
        "a spend that is null" to team.replace("163.2", "null"),
        "a budget that is not whole" to team.replace("\"capUsd\":200", "\"capUsd\":200.5"),
        "a budget below 0" to team.replace("\"capUsd\":200", "\"capUsd\":-200"),
        "a budget that is a string" to team.replace("\"capUsd\":200", "\"capUsd\":\"200\""),
        "a budget beyond what the web reads exactly" to team.replace("\"capUsd\":200", "\"capUsd\":9007199254740992"),
        "no state" to team.replace(",\"state\":\"warning\"", ""),
        "a state that is not one of the three" to team.replace("\"warning\"", "\"close\""),
        "a partial that is false" to team.replace("\"partial\":true", "\"partial\":false"),
        "a partial that is a string" to team.replace("\"partial\":true", "\"partial\":\"true\""),
        "no team part" to team.replace("\"team\":{\"capUsd\":200,\"spentUsd\":163.2,\"state\":\"warning\"},", ""),
        "an org part that is a list" to team.replace("{\"spentUsd\":311.0,\"state\":\"ok\",\"partial\":true}", "[]"),
        "no object" to "[]",
        "no JSON" to "not json",
    ))

    @Test fun aUnitsAnswerThatIsNotWhatTheRoutePromisesIsAFailedRead() = refused({ client.units("acme") }, units, mapOf(
        "another org" to units.replace("\"org\":\"acme\"", "\"org\":\"lab\""),
        "a week that is no date" to units.replace("2026-11-30", "2026-02-30"),
        "a time it was made that is no time" to units.replace("2026-12-02T10:00:00Z", "yesterday"),
        "no rows" to units.replace(",\"units\":[$row]", ""),
        "rows that are not a list" to units.replace("[$row]", row),
        "a unit listed twice" to units.replace("[$row]", "[$row,$row]"),
        "a row of no unit" to units.replace("{\"unit\":\"dev\",", "{"),
        "a unit that is no id" to units.replace("\"dev\"", "\"Dev unit\""),
        "an org row that names a unit" to units.replace("\"total\":{", "\"total\":{\"unit\":\"acme\","),
        "an org row that gives" to units.replace("\"total\":{", "\"total\":{\"givenUsd\":1,"),
        "a state with no budget" to units.replace("\"capUsd\":500,", ""),
        "a budget with no state" to units.replace(",\"state\":\"warning\"", ""),
        "a split said exceeded that is within" to units.replace("\"givenUsd\":600", "\"givenUsd\":400"),
        "a split above the budget not said exceeded" to units.replace(",\"exceeded\":true", ""),
        "an exceeded that is false" to units.replace("\"exceeded\":true", "\"exceeded\":false"),
        "a given that is not whole" to units.replace("\"givenUsd\":600", "\"givenUsd\":600.5"),
        "a spend that is not a number" to units.replace("430.25", "\"430.25\""),
        "no org row" to units.replace("\"total\":{\"spentUsd\":604.5,\"partial\":true},", ""),
        "no object" to "[]",
    ))

    @Test fun everyGeneratedUnitsAnswerIsReadAsGivenAndOneBrokenRowFailsItWhole() {
        val random = java.util.Random(2285)
        repeat(300) { round ->
            val rows = (0 until 1 + random.nextInt(8)).map { index -> generated(random, "unit-$index") }
            val f = BudgetFixture(); f.body = answerOf(rows)
            assertEquals("round $round", rows, (f.client.units("acme") as BudgetRead.Ready).answer.units)
            val target = random.nextInt(rows.size)
            f.body = answerOf(rows).replace(wire(rows[target]), wire(rows[target]).replace("\"spentUsd\":", "\"spentUsd\":-"))
            assertEquals("round $round broken", BudgetRead.Failed(Failure.INVALID_RESPONSE), f.client.units("acme"))
        }
    }

    private fun refused(read: BudgetFixture.() -> BudgetRead<*>, good: String, bad: Map<String, String>) {
        val f = BudgetFixture(); f.body = good
        assertTrue(f.read() is BudgetRead.Ready)
        for ((name, body) in bad) {
            assertNotEquals(name, good, body)
            f.body = body
            assertEquals(name, BudgetRead.Failed(Failure.INVALID_RESPONSE), f.read())
        }
    }

    private fun generated(random: java.util.Random, unit: String): UnitBudget {
        val cap = if (random.nextBoolean()) random.nextInt(2000).toLong() else null
        val given = if (random.nextBoolean()) random.nextInt(2000).toLong() else null
        val state = cap?.let { BudgetState.entries[random.nextInt(3)] }
        return UnitBudget(unit, (1 + random.nextInt(100_000)) / 100.0, cap, state, random.nextBoolean(), given,
            cap != null && given != null && given > cap)
    }

    private fun wire(row: UnitBudget): String = listOfNotNull("\"unit\":\"${row.unit}\"", "\"spentUsd\":${row.spentUsd}",
        row.capUsd?.let { "\"capUsd\":$it" }, row.state?.let { "\"state\":\"${it.wire}\"" }, "\"partial\":true".takeIf { row.partial },
        row.givenUsd?.let { "\"givenUsd\":$it" }, "\"exceeded\":true".takeIf { row.exceeded }).joinToString(",", "{", "}")

    private fun answerOf(rows: List<UnitBudget>) =
        """{"org":"acme","weekStart":"2026-11-30","generatedAt":"2026-12-02T10:00:00Z","total":{"spentUsd":1},"units":${rows.joinToString(",", "[", "]") { wire(it) }}}"""
}
