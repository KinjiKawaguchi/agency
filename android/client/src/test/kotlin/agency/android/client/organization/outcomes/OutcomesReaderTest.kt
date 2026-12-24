package agency.android.client.organization.outcomes

import agency.android.client.node.*
import agency.android.client.organization.KpiUnit
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** The answer is checked whole, as the web's `readOutcomes` does: an unknown unit is kept as unknown, anything malformed refuses it. */
class OutcomesReaderTest {
    private val sample = Json.parseToJsonElement(outcomesSample()).jsonObject

    private fun change(edit: (JsonObject) -> Map<String, JsonElement>) = JsonObject(edit(sample)).toString()
    private fun series(index: Int, edit: (JsonObject) -> Map<String, JsonElement>) = change { root ->
        root + ("series" to JsonArray(root.getValue("series").jsonArray.mapIndexed { i, one -> if (i == index) JsonObject(edit(one.jsonObject)) else one }))
    }
    private fun kpi(edit: (JsonObject) -> Map<String, JsonElement>) = series(0) { it + ("kpi" to JsonObject(edit(it.getValue("kpi").jsonObject))) }
    private fun point(edit: (JsonObject) -> Map<String, JsonElement>) = series(0) {
        it + ("points" to JsonArray(listOf(JsonObject(edit(it.getValue("points").jsonArray.first().jsonObject)))))
    }
    private fun invalid(body: String) = try { readOutcomes(body); fail("read: $body") } catch (failure: NodeFailure) {
        assertEquals(Failure.INVALID_RESPONSE, failure.reason)
    }

    @Test fun aUnitOrAGoodWhenThisAppDoesNotKnowIsKeptAsUnknown() {
        val read = readOutcomes(kpi { it + ("unit" to JsonPrimitive("furlongs")) + ("goodWhen" to JsonPrimitive("sideways")) }).series[0].kpi
        assertEquals(KpiUnit.UNKNOWN, read.unit)
        assertNull(read.goodWhen)
        assertNull(readOutcomes(kpi { it - "goodWhen" }).series[0].kpi.goodWhen)
        assertNull(readOutcomes(kpi { it + ("goodWhen" to JsonPrimitive(1)) }).series[0].kpi.goodWhen)
    }

    @Test fun aSeriesSaysItsPluginCannotBeReadOnlyWhenTheNodeSaysSo() {
        assertFalse(readOutcomes(outcomesSample()).series[0].unread)
        assertTrue(readOutcomes(series(0) { it + ("unread" to JsonPrimitive(true)) }).series[0].unread)
        assertFalse(readOutcomes(series(0) { it + ("unread" to JsonPrimitive(false)) }).series[0].unread)
        invalid(series(0) { it + ("unread" to JsonPrimitive("yes")) })
    }

    @Test fun aSeriesSaysWhyItsPluginHasNoNumberInTheWordsThisAppKnows() {
        fun said(word: JsonPrimitive) = readOutcomes(series(0) { it + ("uncounted" to word) }).series[0].uncounted
        assertNull(readOutcomes(outcomesSample()).series[0].uncounted)
        assertEquals(Uncounted.NOTHING_TO_COUNT, said(JsonPrimitive("nothingToCount")))
        assertEquals(Uncounted.COUNTED_ELSEWHERE, said(JsonPrimitive("countedElsewhere")))
        assertEquals(Uncounted.NO_TEAM_OR_REPOSITORY, said(JsonPrimitive("noTeamOrRepository")))
        assertEquals(Uncounted.SHARED_REPOSITORY, said(JsonPrimitive("sharedRepository")))
        assertNull(said(JsonPrimitive("somethingElse")))
        assertNull(said(JsonPrimitive(1)))
    }

    @Test fun aCurrencyBelongsToMoneyAlone() {
        assertNull(readOutcomes(kpi { it + ("unit" to JsonPrimitive("percent")) }).series[0].kpi.currency)
        assertNull(readOutcomes(kpi { it - "currency" }).series[0].kpi.currency)
        assertEquals("JPY", readOutcomes(outcomesSample()).series[0].kpi.currency)
    }

    @Test fun labelsAndNotesAreMadePrintable() {
        val unsafe = "Name\n‮end"
        val read = readOutcomes(kpi { it + ("label" to JsonPrimitive(unsafe)) }).series[0].kpi
        assertEquals(shownLabel(unsafe), read.label)
        assertEquals(shownLabel(unsafe), readOutcomes(point { it + ("note" to JsonPrimitive(unsafe)) }).series[0].points.single().note)
    }

    @Test fun daysAreAWholeNumberFromOneToNinety() {
        for (days in listOf("0", "91", "2.5", "\"14\"", "null", "true", "-1")) invalid(change { it + ("days" to Json.parseToJsonElement(days)) })
        invalid(change { it - "days" })
        for (days in listOf("1", "14", "90", "30.0")) assertTrue(days, readOutcomes(change { it + ("days" to Json.parseToJsonElement(days)) }).days in 1..90)
    }

    @Test fun aNumberThatIsNotFiniteIsRefused() {
        invalid(outcomesSample().replace("1350000.0", "1e999"))
        invalid(outcomesSample().replace("1350000.0", "-1e999"))
    }

    @Test fun aDayIsADayOfTheCalendar() {
        for (day in listOf("2026-02-30", "2026-13-01", "2026-2-3", "26-02-03", "2026-02-03T00:00", "")) {
            invalid(change { it + ("from" to JsonPrimitive(day)) })
            invalid(change { it + ("until" to JsonPrimitive(day)) })
            invalid(point { it + ("date" to JsonPrimitive(day)) })
        }
        invalid(series(0) { it + ("before" to JsonObject(it.getValue("before").jsonObject + ("date" to JsonPrimitive("2026-02-30")))) })
    }

    @Test fun aNumberIsAFiniteNumberWrittenAsANumber() {
        for (value in listOf("\"1\"", "null", "true", "[]", "{}")) invalid(point { it + ("value" to Json.parseToJsonElement(value)) })
        invalid(point { it - "value" })
        assertEquals(-3.5, readOutcomes(point { it + ("value" to JsonPrimitive(-3.5)) }).series[0].points.single().value, 0.0)
    }

    @Test fun listsAndObjectsThatAreNotWhatTheyShouldBeAreRefused() {
        for (key in listOf("series", "org", "generatedAt")) invalid(change { it - key })
        invalid(change { it + ("series" to JsonPrimitive("none")) })
        invalid(series(0) { it + ("points" to JsonObject(emptyMap())) })
        invalid(series(0) { it - "points" })
        invalid(series(0) { it - "kpi" })
        invalid(series(0) { it + ("before" to JsonPrimitive("2026-10-31")) })
        for (key in listOf("id", "label")) {
            invalid(kpi { it - key })
            invalid(kpi { it + (key to JsonPrimitive("")) })
        }
        invalid("[]")
        invalid("not json")
    }

    @Test fun aNullIsAnAbsentKeyAsTheWebReadsIt() {
        assertNull(readOutcomes(series(0) { it + ("before" to JsonNull) }).series[0].before)
        assertNull(readOutcomes(point { it + ("note" to JsonNull) }).series[0].points.single().note)
        assertNull(readOutcomes(kpi { it + ("currency" to JsonNull) }).series[0].kpi.currency)
    }

    @Test fun aKpiWithNoNumbersAndNoBaselineIsRead() {
        val last = readOutcomes(outcomesSample()).series.last()
        assertTrue(last.points.isEmpty() && last.before == null)
        assertEquals(emptyList<KpiSeries>(), readOutcomes(change { it + ("series" to JsonArray(emptyList())) }).series)
    }
}
