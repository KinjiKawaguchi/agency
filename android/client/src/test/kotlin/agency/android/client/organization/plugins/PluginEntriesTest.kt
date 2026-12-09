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

    @Test fun theKeysAreNamesAndWhetherEachIsSetAbsentMeansNotKnownEmptyMeansNoneAndNullRefuses() {
        fun withKeys(keys: String?) = body(entry("p").replace("\"attachedTo\":[]", "\"attachedTo\":[]" + (keys?.let { ",\"keys\":$it" } ?: "")))
        assertNull(readPluginEntries(withKeys(null)).single().keys)
        assertEquals(emptyList<PluginKey>(), readPluginEntries(withKeys("[]")).single().keys)
        assertEquals(listOf(PluginKey("GITHUB_TOKEN", true), PluginKey("OTHER", false)),
            readPluginEntries(withKeys("""[{"name":"GITHUB_TOKEN","isSet":true},{"name":"OTHER","isSet":false}]""")).single().keys)
        for (bad in listOf("null", "{}", "5", "[5]", "[null]", """[{"name":"A"}]""", """[{"isSet":true}]""", """[{"name":"A","isSet":"true"}]""", """[{"name":"A","isSet":null}]""", """[{"name":"","isSet":true}]""",
            """[{"name":5,"isSet":true}]"""))
            assertEquals(bad, Failure.INVALID_RESPONSE, refused(withKeys(bad)))
        assertEquals(20, readPluginEntries(withKeys((1..20).joinToString(",", "[", "]") { """{"name":"K$it","isSet":true}""" })).single().keys!!.size)
        assertEquals(Failure.INVALID_RESPONSE, refused(withKeys((1..21).joinToString(",", "[", "]") { """{"name":"K$it","isSet":true}""" })))
    }

    @Test fun aKeysNameIsMadePrintableAndAtMostTwoHundredCodePointsAndNoValueIsRead() {
        val one = readPluginEntries(body(entry("p").replace("\"attachedTo\":[]", "\"attachedTo\":[],\"keys\":[{\"name\":\"A\\u202eB\",\"isSet\":true,\"value\":\"secret\"}]"))).single()
        assertEquals(listOf(PluginKey("A?B", true)), one.keys)
        assertTrue("secret" !in one.toString())
        fun named(name: String) = body(entry("p").replace("\"attachedTo\":[]", "\"attachedTo\":[],\"keys\":[{\"name\":\"$name\",\"isSet\":false}]"))
        assertEquals(200, readPluginEntries(named("x".repeat(200))).single().keys!!.single().name.length)
        assertEquals(Failure.INVALID_RESPONSE, refused(named("x".repeat(201))))
    }

    @Test fun anIdThatIsNotRepeatedAndAtMostTwoHundredPluginsAreRead() {
        assertEquals(Failure.INVALID_RESPONSE, refused(body(entry("a"), entry("a"))))
        assertEquals(200, readPluginEntries(body(*(1..200).map { entry("p$it") }.toTypedArray())).size)
        assertEquals(Failure.INVALID_RESPONSE, refused(body(*(1..201).map { entry("p$it") }.toTypedArray())))
    }

    @Test fun theOrgAndTheUnitAPluginIsAttachedToAreIdsInTheFormOfAPathPartAndNoOtherAnswerIsRead() {
        fun at(org: String, unit: String) = body(entry("p", attached = """[{"org":"$org","unit":"$unit"}]"""))
        assertEquals(listOf(UnitRef("acme", "app-1")), readPluginEntries(at("acme", "app-1")).single().attachedTo)
        for ((org, unit) in listOf("A" to "app", "acme" to "App", "a/b" to "app", "acme" to "a/b", "" to "app", "acme" to "", ".." to "app", "acme" to "..", "a b" to "app", "acme" to "a\u202eb",
            "-a" to "app", "acme" to "-a", "x".repeat(41) to "app", "acme" to "x".repeat(41), "acme?x=1" to "app", "ac\nme" to "app"))
            assertEquals("$org $unit", Failure.INVALID_RESPONSE, refused(at(org, unit)))
        assertEquals(40, readPluginEntries(at("x".repeat(40), "y".repeat(40))).single().attachedTo.single().org.length)
    }

    @Test fun anEntryAttachedToAtMostOneHundredPlacesIsRead() {
        fun at(count: Int) = body(entry("p", attached = (1..count).joinToString(",", "[", "]") { """{"org":"acme","unit":"u$it"}""" }))
        assertEquals(100, readPluginEntries(at(100)).single().attachedTo.size)
        assertEquals(Failure.INVALID_RESPONSE, refused(at(101)))
    }
}
