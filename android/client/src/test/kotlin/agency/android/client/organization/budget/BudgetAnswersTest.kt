package agency.android.client.organization.budget

import agency.android.client.node.Failure
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2285: no absent cap, partial amount or malformed number becomes a complete zero. */
class BudgetAnswersTest {
    @Test fun unitCapsAndGivenRemainOptionalAndPartialSpendIsALowerBound() {
        val f = BudgetFixture()
        val row = (f.reader.units("acme") as BudgetRead.Ready).value.units.single()
        assertEquals(12.5, row.amount.spent, 0.0); assertEquals(50L, row.amount.cap)
        assertEquals(60L, row.given); assertTrue(row.exceeded); assertTrue(row.amount.partial)
        f.body = unitsBody("""{"unit":"root","spentUsd":0}""")
        val absent = (f.reader.units("acme") as BudgetRead.Ready).value.units.single()
        assertNull(absent.amount.cap); assertNull(absent.amount.state); assertNull(absent.given)
        f.body = unitsBody("""{"unit":"root","spentUsd":0,"capUsd":0,"state":"over","givenUsd":0}""")
        val zero = (f.reader.units("acme") as BudgetRead.Ready).value.units.single()
        assertEquals(0L, zero.amount.cap); assertEquals(0L, zero.given); assertEquals("over", zero.amount.state)
    }
    @Test fun teamPartialAndWeekAreKeptInsteadOfInventingCurrentWeek() {
        val f = BudgetFixture(); f.body = teamBody("""{"spentUsd":0,"state":"ok","partial":true}""")
        val team = (f.reader.team("acme", "app") as BudgetRead.Ready).value
        assertEquals("2026-11-23", team.weekStart); assertTrue(team.team.partial); assertNull(team.team.cap)
    }
    @Test fun malformedUnitAnswersCannotReachTheScreen() {
        val f = BudgetFixture(); val good = unitsBody()
        val bad = listOf("null", "{}", "[]", "{", good.replace("acme", "other"),
            good.replace("2026-11-23", "2026-02-30"), good.replace("00:00:00Z", "broken"),
            unitsBody("$unitRow,$unitRow"), unitsBody(unitRow.replace("\"root\"", "\"\"")),
            unitsBody(unitRow.replace("12.5", "-1")), unitsBody(unitRow.replace("12.5", "1e999")),
            unitsBody(unitRow.replace("12.5", "\"12.5\"")), unitsBody(unitRow.replace(":50,", ":1.5,")),
            unitsBody(unitRow.replace(":50,", ":9007199254740992,")),
            unitsBody(unitRow.replace("\"state\":\"ok\",", "")),
            unitsBody(unitRow.replace("\"capUsd\":50,", "")),
            unitsBody(unitRow.replace("\"ok\"", "\"future\"")),
            unitsBody(unitRow.replace("\"partial\":true", "\"partial\":false")),
            unitsBody(unitRow.replace("\"exceeded\":true", "\"exceeded\":false")),
            unitsBody(unitRow.replace("\"exceeded\":true,", "")),
            unitsBody(unitRow.replace(":60,", ":40,")),
            good.replace("\"total\":{", "\"total\":{\"unit\":\"root\","))
        for (body in bad) { f.body = body; assertEquals(body, BudgetRead.Failed(Failure.INVALID_RESPONSE), f.reader.units("acme")) }
        f.body = good; assertTrue(f.reader.units("acme") is BudgetRead.Ready)
    }
    @Test fun teamNumbersAndBothPartsAreValidated() {
        val f = BudgetFixture()
        for (body in listOf(teamBody().replace("2026-11-23", "yesterday"), teamBody().replace("12.5", "-1"),
            teamBody().replace("\"state\":\"ok\"", "\"state\":\"future\""),
            teamBody().replace("\"org\":{", "\"org\":{\"partial\":false,"))) {
            f.body = body; assertEquals(BudgetRead.Failed(Failure.INVALID_RESPONSE), f.reader.team("acme", "app"))
        }
    }
}
