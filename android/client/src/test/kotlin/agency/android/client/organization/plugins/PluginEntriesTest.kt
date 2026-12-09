package agency.android.client.organization.plugins

import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The plugins the node lists, as the readers of the list share them: what an entry holds, and that one that cannot be read refuses the whole answer. */
class PluginEntriesTest {
    private fun entry(id: String, isOn: String = "true", settings: String = "[]", attached: String = "[]") =
        """{"id":"$id","label":"Maintenance","reads":"alerts","isOn":$isOn,"settings":$settings,"rules":[],"attachedTo":$attached}"""
    private fun body(vararg entries: String) = """{"plugins":[${entries.joinToString(",")}]}"""
    private fun refused(answer: String) = try { readPluginEntries(answer); null } catch (failure: NodeFailure) { failure.reason }

    @Test fun anEntryHoldsItsWordsWhetherItIsOnWhereItIsAttachedAndWhetherEverySettingHasADefault() {
        val answer = body(
            entry("plain", attached = """[{"org":"acme","unit":"app"}]"""),
            entry("off", isOn = "false"),
            entry("typed", settings = """[{"name":"host","kind":"url"}]"""),
            entry("defaulted", settings = """[{"name":"window","kind":"integer","default":7}]"""))
        assertEquals(listOf(
            PluginEntry("plain", "Maintenance", "alerts", true, listOf(UnitRef("acme", "app")), true),
            PluginEntry("off", "Maintenance", "alerts", false, emptyList(), true),
            PluginEntry("typed", "Maintenance", "alerts", true, emptyList(), false),
            PluginEntry("defaulted", "Maintenance", "alerts", true, emptyList(), true)), readPluginEntries(answer))
    }

    @Test fun oneEntryThatCannotBeReadRefusesTheWholeAnswerWhereverItStands() {
        val bad = entry("bad", isOn = "\"yes\"")
        for (answer in listOf(body(bad, entry("a"), entry("b")), body(entry("a"), bad, entry("b")), body(entry("a"), entry("b"), bad)))
            assertEquals(answer, Failure.INVALID_RESPONSE, refused(answer))
    }

    @Test fun theWordsAPluginWroteArePrintableAndAtMostTwoHundredCodePointsEach() {
        val entries = readPluginEntries(entry("p").replace("\"Maintenance\"", "\"A\\u202eB\"").replace("\"alerts\"", "\"C\\u202eD\"").let { body(it) })
        assertEquals("A?B", entries.single().label)
        assertEquals("C?D", entries.single().reads)
        val longest = "\uD83D\uDE00".repeat(200)
        assertEquals("200 code points are 400 characters and are read", longest, readPluginEntries(body(entry("p").replace("Maintenance", longest))).single().label)
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("p").replace("Maintenance", longest + "x"))))
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("p").replace("alerts", "x".repeat(201)))))
    }

    @Test fun aTextIsAStringThatIsNotEmptyAndWhetherItIsOnIsABooleanThatIsThere() {
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("p").replace("\"id\":\"p\"", "\"id\":5"))))
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("p", isOn = "\"true\""))))
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("p", isOn = "null"))))
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("p").replace("\"isOn\":true,", ""))))
    }

    @Test fun anIdThatIsNotRepeatedAndAtMostTwoHundredPluginsAreRead() {
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("a"), entry("a"))))
        assertEquals(200, readPluginEntries(body(*(1..200).map { entry("p$it") }.toTypedArray())).size)
        assertEquals(Failure.INVALID_RESPONSE, refused(body(*(1..201).map { entry("p$it") }.toTypedArray())))
    }

    @Test fun anEntryAttachedToAtMostOneHundredPlacesIsRead() {
        fun at(count: Int) = body(entry("p", attached = (1..count).joinToString(",", "[", "]") { """{"org":"acme","unit":"u$it"}""" }))
        assertEquals(100, readPluginEntries(at(100)).single().attachedTo.size)
        assertEquals(Failure.INVALID_RESPONSE, refused(at(101)))
    }
}
