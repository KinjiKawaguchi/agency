package agency.android.client.organization.plugins

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The node's plugins and where each is attached: who is asked, and what the add sheet may list. */
class UnitPluginSpecsClientTest {
    private fun spec(id: String, isOn: Boolean = true, settings: String = "[]", attached: String = "[]", label: String = "Maintenance") =
        """{"id":"$id","label":"$label","reads":"alerts","provider":"node","isOn":$isOn,"settings":$settings,"rules":[],"attachedTo":$attached}"""
    private fun body(vararg specs: String) = """{"plugins":[${specs.joinToString(",")}]}"""

    private class Fixture(guest: Boolean = false) {
        val paths = mutableListOf<String>()
        var status = 200
        var body = ""
        private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList())), emptyList(), guest)
        val client = UnitPluginSpecsClient(viewer) { path -> paths += path; NodeResponse(status, body) }
    }

    @Test fun aGuestIsNotAskedAndANodeThatDoesNotAllowOrDoesNotKnowTheRouteHasNothingToShow() {
        val guest = Fixture(guest = true)
        assertEquals(SpecsRead.Denied, guest.client.read())
        assertTrue(guest.paths.isEmpty())
        for (status in listOf(403, 404)) { val f = Fixture(); f.status = status; assertEquals(SpecsRead.Denied, f.client.read()); assertEquals(listOf("/api/plugins"), f.paths) }
    }

    @Test fun aSignInEndAndAnyOtherFailureAreFailures() {
        for (status in listOf(302, 401)) { val f = Fixture(); f.status = status; assertEquals(SpecsRead.Failed(Failure.NOT_ADMITTED), f.client.read()) }
        for (status in listOf(429, 500, 503)) { val f = Fixture(); f.status = status; assertEquals(SpecsRead.Failed(Failure.REJECTED), f.client.read()) }
    }

    @Test fun aPluginCanBeAttachedWhenItIsOnAndEverySettingItTakesHasADefault() {
        val f = Fixture()
        f.body = body(
            spec("plain"), spec("off", isOn = false), spec("defaulted", settings = """[{"name":"window","label":"Window","kind":"integer","default":7}]"""),
            spec("typed", settings = """[{"name":"host","label":"Host","kind":"url"}]"""),
            spec("mixed", settings = """[{"name":"a","label":"A","kind":"text","default":"x"},{"name":"b","label":"B","kind":"text"}]"""),
            spec("taken", attached = """[{"org":"acme","unit":"app"},{"org":"other","unit":"site"}]"""))
        val plugins = (f.client.read() as SpecsRead.Ready).plugins
        assertEquals(mapOf("plain" to true, "off" to false, "defaulted" to true, "typed" to false, "mixed" to false, "taken" to true), plugins.associate { it.id to it.isAttachable })
        assertEquals(listOf(UnitRef("acme", "app"), UnitRef("other", "site")), plugins.single { it.id == "taken" }.attachedTo)
    }

    @Test fun theWordsAPluginWroteArePrintable() {
        val f = Fixture(); f.body = body(spec("p", label = "A\\u202eB"))
        assertEquals("A?B", (f.client.read() as SpecsRead.Ready).plugins.single().label)
    }

    @Test fun oneBadPluginAmongGoodOnesRefusesTheWholeReadAndNoneOfThemIsShown() {
        val f = Fixture()
        f.body = body(spec("good"), spec("bad").replace("\"isOn\":true", "\"isOn\":\"yes\""), spec("also-good"))
        assertEquals(SpecsRead.Failed(Failure.INVALID_RESPONSE), f.client.read())
    }

    @Test fun anAnswerThatIsNotWhatTheNodeSaysIsAFailure() {
        val f = Fixture()
        val bad = listOf("null", "{}", "[]", "{", body(spec("p"), spec("p")), body(spec("p").replace("\"isOn\":true", "\"isOn\":\"yes\"")), body(spec("p").replace("\"settings\":[]", "\"settings\":null")),
            body(spec("p").replace("\"attachedTo\":[]", "\"attachedTo\":[{\"org\":\"acme\"}]")), body(spec("p").replace("\"id\":\"p\"", "\"id\":\"\"")), body(spec("p").replace("\"reads\":\"alerts\",", "")))
        for (answer in bad) { f.body = answer; assertEquals(answer, SpecsRead.Failed(Failure.INVALID_RESPONSE), f.client.read()) }
    }
}
