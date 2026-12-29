package agency.android.client.held

import agency.android.client.inbox.RootChange
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.*
import org.junit.Test

/** The KPI a held `addKpi` asks for: read from the node's answer, written back as it was read, and worded from its parts. */
class HeldNewKpiTest {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private fun read(newKpi: String): RootChange =
        json.decodeFromString("""{"id":"c","org":"acme","kind":"addKpi","what":"the node's words","receivedAt":"2026-12-10T00:00:00Z","newKpi":$newKpi}""")
    private fun written(change: RootChange) = json.parseToJsonElement(json.encodeToString(RootChange.serializer(), change)).jsonObject["newKpi"]

    private val words = object : HeldWords {
        private val table = mapOf(
            "root.addKpi" to "add {kpi} in {unit}, {better}", "root.kpiUnit.percent" to "%", "root.kpiUnit.count" to "items", "root.kpiUnit.ratio" to "times",
            "root.kpiUnit.seconds" to "seconds", "root.kpiUnit.usd" to "dollars", "root.kpiBetter.higher" to "up", "root.kpiBetter.lower" to "down",
        )
        override fun has(key: String) = key in table
        override fun text(key: String, vararg values: Pair<String, Any>) = values.fold(table.getValue(key)) { said, (name, value) -> said.replace("{$name}", "$value") }
    }
    private fun said(kpi: HeldNewKpi?) = describeHeldChange(HeldFields("addKpi", "acme", "the node's words", newKpi = kpi), null, words)

    @Test fun thePartsAreRead() {
        assertEquals(HeldNewKpi("Revenue", "money", "USD", "higher"), read("""{"id":"kpi-1","label":"Revenue","unit":"money","currency":"USD","goodWhen":"higher"}""").newKpi)
        assertEquals(HeldNewKpi("Sign-ups"), read("""{"label":"Sign-ups","unit":7,"currency":"","goodWhen":null}""").newKpi)
        for (other in listOf("null", "\"signups\"", "{}", """{"label":""}""", """{"label":7}""")) assertNull(other, read(other).newKpi)
    }

    @Test fun whatWasReadIsWrittenBackWithoutThePartsThatAreNotThere() {
        for (given in listOf("""{"label":"Revenue","unit":"money","currency":"USD","goodWhen":"higher"}""", """{"label":"Sign-ups"}""")) {
            assertEquals(json.parseToJsonElement(given), written(read(given)))
        }
        assertEquals(JsonNull, written(read("null")))
    }

    @Test fun theSentenceSaysTheUnitAndTheDirection() {
        val count = HeldNewKpi("Sign-ups", "count", goodWhen = "higher")
        assertEquals("add Sign-ups in items, up", said(count))
        assertEquals("add Sign-ups in %, down", said(count.copy(unit = "percent", goodWhen = "lower")))
        assertEquals("add Sign-ups in times, up", said(count.copy(unit = "ratio")))
        assertEquals("add Sign-ups in seconds, up", said(count.copy(unit = "seconds")))
        assertEquals("add Sign-ups in dollars, up", said(count.copy(unit = "money", currency = "USD")))
        assertEquals("add Sign-ups in JPY, up", said(count.copy(unit = "money", currency = "JPY")))
    }

    @Test fun aKpiThatCannotBeSaidKeepsTheNodesWords() {
        val count = HeldNewKpi("Sign-ups", "count", goodWhen = "higher")
        val unread = listOf(null, count.copy(unit = null), count.copy(unit = "usd"), count.copy(unit = "money"), count.copy(goodWhen = null), count.copy(goodWhen = "sideways"))
        for (kpi in unread) assertEquals("$kpi", "the node's words", said(kpi))
    }
}
