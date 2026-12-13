package agency.android.client.organization.plugins

import agency.android.client.inbox.*
import agency.android.client.inbox.explanation.CellTone
import agency.android.client.inbox.explanation.Part
import agency.android.client.inbox.explanation.Tone
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The owner's plugin panels of a unit: who is asked, in which language, and what is kept of the answer. */
class UnitPluginsClientTest {
    @Test fun aGuestAndAnOrgOfNoAccountAreNotAskedAndABadNameIsRefusedBeforeTheNetwork() {
        val guest = PluginsFixture(guest = true)
        assertEquals(PluginsRead.Denied, guest.reader.read("acme", "app", "ja"))
        val f = PluginsFixture()
        assertEquals(PluginsRead.Denied, f.reader.read("outside", "app", "ja"))
        assertEquals(PluginsRead.Failed(Failure.INVALID_INPUT), f.reader.read("../acme", "app", "ja"))
        assertEquals(PluginsRead.Failed(Failure.INVALID_INPUT), f.reader.read("acme", "../app", "ja"))
        assertTrue(guest.paths.isEmpty() && f.paths.isEmpty())
    }

    @Test fun theLanguageIsAskedForAndOnlyJapaneseAndEnglishAreAsked() {
        val f = PluginsFixture()
        f.reader.read("acme", "app", "ja")
        f.reader.read("acme", "app", "en")
        assertEquals(listOf("/api/orgs/acme/units/app/plugins?lang=ja", "/api/orgs/acme/units/app/plugins?lang=en"), f.paths)
        assertEquals(PluginsRead.Failed(Failure.INVALID_INPUT), f.reader.read("acme", "app", "fr"))
        assertEquals(PluginsRead.Failed(Failure.INVALID_INPUT), f.reader.read("acme", "app", "ja&x=1"))
        assertEquals(2, f.paths.size)
    }

    @Test fun aRefusalForNotBeingTheOwnerEndsTheAsksOfThatOrgAndANotFoundEndsNothing() {
        val refused = PluginsFixture(); refused.status = 403
        repeat(2) { assertEquals(PluginsRead.Denied, refused.reader.read("acme", "app", "ja")) }
        assertEquals(PluginsRead.Denied, refused.reader.read("acme", "site", "ja"))
        assertEquals(1, refused.paths.size)
        refused.status = 200; refused.body = pluginsBody(org = "other")
        assertTrue(refused.reader.read("other", "app", "ja") is PluginsRead.Ready)
        val absent = PluginsFixture(); absent.status = 404
        assertEquals(PluginsRead.Denied, absent.reader.read("acme", "app", "ja"))
        assertEquals(PluginsRead.Denied, absent.reader.read("acme", "app", "ja"))
        assertEquals("a not found is asked again, for it is the answer for one unit", 2, absent.paths.size)
        absent.status = 200; absent.body = pluginsBody(unit = "site")
        assertTrue(absent.reader.read("acme", "site", "ja") is PluginsRead.Ready)
    }

    @Test fun failuresNeverExposeNodeTextAndCanBeRetried() {
        for (status in listOf(302, 401, 429, 500, 503)) {
            val f = PluginsFixture(); f.status = status; f.body = "private node reason"
            assertEquals(PluginsRead.Failed(if (status in listOf(302, 401)) Failure.NOT_ADMITTED else Failure.REJECTED), f.reader.read("acme", "app", "ja"))
            f.status = 200; f.body = pluginsBody()
            assertTrue(f.reader.read("acme", "app", "ja") is PluginsRead.Ready)
        }
        val f = PluginsFixture(); f.offline = true
        assertEquals(PluginsRead.Failed(Failure.TRANSPORT), f.reader.read("acme", "app", "ja"))
    }

    @Test fun anAnswerForAnotherOrgOrUnitOrWithARepeatedPluginOrRuleOrABrokenShapeIsAFailure() {
        val f = PluginsFixture()
        val good = pluginsBody()
        val bad = listOf("null", "{}", "[]", "{", good.replace("\"org\":\"acme\"", "\"org\":\"other\""), good.replace("\"unit\":\"app\",\"panels\"", "\"unit\":\"site\",\"panels\""),
            pluginsBody(panels = panel("p") + "," + panel("p")), pluginsBody(panels = panel("p", rules = rule("r") + "," + rule("r"))),
            pluginsBody(panels = panel("p").replace("\"everySeconds\":3600", "\"everySeconds\":0")), pluginsBody(panels = panel("p").replace("\"everySeconds\":3600", "\"everySeconds\":\"3600\"")),
            pluginsBody(panels = panel("p").replace("\"label\":\"Maintenance\"", "\"label\":null")), pluginsBody(panels = panel("p").replace("\"rules\":[]", "\"rules\":null")),
            pluginsBody(panels = panel("p", rules = rule("r").replace("\"kind\":\"atMost\",", ""))))
        for (body in bad) { f.body = body; assertEquals(body, PluginsRead.Failed(Failure.INVALID_RESPONSE), f.reader.read("acme", "app", "ja")) }
    }

    @Test fun anAnswerWithNoPanelIsAnAnswerAndNotAFailure() {
        val f = PluginsFixture(); f.body = pluginsBody(panels = "")
        assertEquals(PluginsRead.Ready(UnitPanels("acme", "app", emptyList())), f.reader.read("acme", "app", "ja"))
    }

    @Test fun aStateTheClientDoesNotKnowIsAPanelThatCannotBeReadAndARuleThatIsNotKnown() {
        val f = PluginsFixture()
        f.body = pluginsBody(panels = panel("p", state = "someday", rules = rule("r", state = "someday") + "," + rule("s", state = "ok") + "," + rule("t", state = "broken") + "," + rule("u", state = "off")))
        val panel = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single()
        assertEquals(PanelState.UNREADABLE, panel.state)
        assertEquals(listOf(RuleState.UNKNOWN, RuleState.KEPT, RuleState.BROKEN, RuleState.OFF), panel.rules.map { it.state })
        for ((word, state) in listOf("waiting" to PanelState.WAITING, "ok" to PanelState.OK, "stale" to PanelState.STALE, "unreadable" to PanelState.UNREADABLE)) {
            f.body = pluginsBody(panels = panel("p", state = word, parts = TEXT))
            assertEquals(word, state, (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single().state)
        }
    }

    @Test fun theWordsAPluginWroteArePrintable() {
        val f = PluginsFixture()
        f.body = pluginsBody(panels = panel("p", label = "A\u202eB", reads = "C\\u0007D", rules = rule("r", label = "E\\u200bF")))
        val panel = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single()
        assertEquals(listOf("A?B", "C?D", "E?F"), listOf(panel.label, panel.reads, panel.rules.single().label))
    }

    @Test fun onlyACurrentAnswersPartsAreKeptAndNoPartOfAnythingElse() {
        val f = PluginsFixture()
        for (state in listOf("waiting", "stale", "unreadable")) {
            f.body = pluginsBody(panels = panel("p", state = state, parts = TEXT))
            assertTrue(state, (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single().parts.isEmpty())
        }
        f.body = pluginsBody(panels = panel("p", state = "ok", parts = TEXT))
        assertEquals(listOf<Part>(Part.Text(null, "All fine")), (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single().parts)
    }

    @Test fun partsThatDoNotParseMakeThePanelOneThatCannotBeReadAndNotTheAnswerAFailure() {
        val f = PluginsFixture()
        val bad = listOf("""[{"type":"mock","title":"t","html":"<p>x</p>","fallback":"f"}]""", """[{"type":"text"}]""", """[{"type":"table","columns":["a"],"rows":[["x","y"]]}]""",
            """[{"type":"text","text":"x","tone":"loud"}]""", "{}", "[" + List(21) { TEXT_PART }.joinToString(",") + "]",
            """[{"type":"table","columns":["a"],"rows":[["x"]],"tones":[{"row":1,"column":0,"tone":"warn"}]}]""",
            """[{"type":"table","columns":["a"],"rows":[["x"]],"tones":[{"row":0,"column":0,"tone":"warn"},{"row":0,"column":0,"tone":"good"}]}]""",
            """[{"type":"table","columns":["a"],"rows":[["x"]],"tones":[{"row":4294967296,"column":0,"tone":"warn"}]}]""",
            """[{"type":"table","columns":["a"],"rows":[["x"]],"tones":[{"row":0,"column":4294967296,"tone":"warn"}]}]""",
            """[{"type":"table","columns":["a"],"rows":[["x"]],"tones":[{"row":18446744073709551616,"column":0,"tone":"warn"}]}]""")
        for (parts in bad) {
            f.body = pluginsBody(panels = panel("p", state = "ok", parts = parts))
            val panel = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single()
            assertEquals(parts, PanelState.UNREADABLE to emptyList<Part>(), panel.state to panel.parts)
        }
    }

    private fun ruleWith(extra: String, unit: String = "count", kind: String = "atMost") =
        """{"rule":"r","label":"No alert","kind":"$kind","unit":"$unit","state":"broken"$extra}"""

    private fun rulesOf(extra: String, unit: String = "count", kind: String = "atMost"): PluginPanel {
        val f = PluginsFixture()
        f.body = pluginsBody(panels = panel("p", rules = ruleWith(extra, unit, kind)))
        return (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single()
    }

    @Test fun aRuleKeepsItsUnitItsMeasureItsLimitAndWhatBreaksItAsTheNodeWroteThem() {
        val rule = rulesOf(""","measure":"3","limit":"0.5","beyond":{"count":12,"items":["a","b"]}""", unit = "seconds").rules.single()
        assertEquals(PanelRule("r", "No alert", RuleState.BROKEN, RuleUnit.SECONDS, "3", "0.5", Beyond(12, listOf("a", "b"))), rule)
        assertEquals(PanelRule("r", "No alert", RuleState.BROKEN, RuleUnit.COUNT), rulesOf("").rules.single())
        for ((word, unit) in listOf("count" to RuleUnit.COUNT, "percent" to RuleUnit.PERCENT, "seconds" to RuleUnit.SECONDS, "ratio" to RuleUnit.RATIO, "someday" to RuleUnit.RATIO)) {
            assertEquals(word, unit, rulesOf("", word).rules.single().unit)
        }
    }

    @Test fun aRuleKeepsItsKindAndAKindThisClientDoesNotKnowIsOther() {
        for ((word, kind) in listOf("atMost" to RuleKind.AT_MOST, "atLeast" to RuleKind.AT_LEAST, "between" to RuleKind.OTHER)) {
            assertEquals(word, kind, rulesOf("", kind = word).rules.single().kind)
        }
    }

    @Test fun aRuleWhoseFiguresDoNotParseMakesItsPanelOneThatCannotBeReadAndNotTheAnswerAFailure() {
        val bad = listOf(""","measure":3""", ""","measure":"3.50"""", ""","measure":"01"""", ""","measure":"1e3"""", ""","measure":null""", ""","limit":0.5""", ""","limit":"-"""", ""","limit":"1234567890123456"""",
            ""","beyond":null""", ""","beyond":[]""", ""","beyond":{"count":1}""", ""","beyond":{"items":["a"]}""", ""","beyond":{"count":"1","items":["a"]}""", ""","beyond":{"count":-1,"items":[]}""",
            ""","beyond":{"count":1,"items":[1]}""", ""","beyond":{"count":0,"items":["a"]}""", ""","beyond":{"count":11,"items":["1","2","3","4","5","6","7","8","9","10","11"]}""",
            ""","beyond":{"count":1,"items":["${"x".repeat(201)}"]}""")
        for (extra in bad) {
            val panel = rulesOf(extra)
            assertEquals(extra, PanelState.UNREADABLE to emptyList<PanelRule>(), panel.state to panel.rules)
            assertEquals("Maintenance", panel.label)
        }
    }

    @Test fun theNamesThatBreakARuleAreAtMostTenPrintableAndNoMoreThanTheCount() {
        val ten = List(10) { "n$it" }.joinToString(",") { "\"$it\"" }
        assertEquals(10, rulesOf(""","beyond":{"count":10,"items":[$ten]}""").rules.single().beyond!!.items.size)
        assertEquals(10, rulesOf(""","beyond":{"count":4000,"items":[$ten]}""").rules.single().beyond!!.items.size)
        assertEquals(listOf("A?B"), rulesOf(""","beyond":{"count":1,"items":["A\u202eB"]}""").rules.single().beyond!!.items)
    }

    @Test fun theLimitsASaveSendsBackAreTheOwnersOwnAndNeverTheLimitInForceOfARule() {
        val f = PluginsFixture()
        val ownLimits = ",\"limits\":[{\"rule\":\"r\",\"limit\":\"7\"}]"
        val withLimit = ruleWith(",\"limit\":\"0\",\"measure\":\"3\"")
        f.body = pluginsBody(panels = panel("p", rules = withLimit).dropLast(1) + onBroken + ownLimits + settingsMember + "}")
        val panel = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single()
        assertEquals("0", panel.rules.single().limit)
        assertEquals(listOf(PluginLimit("r", "7")), panel.held!!.limits)
    }

    private val onBroken = ",\"onBroken\":[\"mark\",\"notify\"]"
    private val limitsMember = ",\"limits\":[{\"rule\":\"alerts\",\"limit\":\"0\"}]"
    private val settingsMember = ",\"settings\":{\"window\":7,\"host\":\"git.example\",\"lines\":[\"a\",\"b\"]}"
    private val ownHeld = onBroken + limitsMember + settingsMember

    private fun ownPanel(extra: String, unit: String = "app") = panel("p").replace("\"unit\":\"app\"", "\"unit\":\"$unit\"").dropLast(1) + extra + "}"

    @Test fun theOwnPanelHoldsWhatTheAttachmentHoldsWhenTheNodeGaveAllThreeMembersAndNoOtherPanelDoes() {
        val f = PluginsFixture()
        f.body = pluginsBody(panels = ownPanel(ownHeld) + "," + ownPanel(ownHeld, unit = "product").replace("\"plugin\":\"p\"", "\"plugin\":\"q\""))
        val panels = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels
        val held = panels.single { it.plugin == "p" }.held!!
        assertEquals(HeldAttachment(3600, listOf("mark", "notify"), listOf(PluginLimit("alerts", "0")), held.settings), held)
        assertEquals("""{"window":7,"host":"git.example","lines":["a","b"]}""", held.settings.toString())
        assertNull(panels.single { it.plugin == "q" }.held)
    }

    @Test fun aPanelMissingAnyOfTheThreeMembersOrHoldingAMalformedOneHasNoneAndIsStillAPanel() {
        val f = PluginsFixture()
        val missing = listOf(limitsMember + settingsMember, onBroken + settingsMember, onBroken + limitsMember)
        val malformed = listOf(ownHeld.replace("\"mark\"", "\"Mark\""), ownHeld.replace("\"limit\":\"0\"", "\"limit\":0"), ownHeld.replace("\"window\":7", "\"window\":{\"a\":1}"),
            ownHeld.replace("\"window\":7", "\"window\":7.5"), ownHeld.replace("[\"mark\",\"notify\"]", "[\"a\",\"b\",\"c\",\"d\"]"), onBroken + limitsMember + ",\"settings\":[]")
        for (extra in missing + malformed) {
            f.body = pluginsBody(panels = ownPanel(extra))
            val panel = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single()
            assertNull(extra, panel.held)
            assertEquals("Maintenance", panel.label)
        }
    }

    @Test fun aPartOfATypeTheClientDoesNotKnowIsLeftOutAndTheOthersStay() {
        val f = PluginsFixture()
        f.body = pluginsBody(panels = panel("p", state = "ok", parts = """[{"type":"hologram","x":1},$TEXT_PART]"""))
        val panel = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single()
        assertEquals(PanelState.OK to listOf<Part>(Part.Text(null, "All fine")), panel.state to panel.parts)
    }

    @Test fun theTonesOfATextAndOfTheCellsOfATableAreKeptAndFollowTheRowsThatAreShown() {
        val f = PluginsFixture()
        val table = """{"type":"table","title":"Repos","columns":["Repo","Alerts"],"rows":[["a","0"],["",""],["b","3"]],"tones":[{"row":0,"column":1,"tone":"good"},{"row":2,"column":1,"tone":"warn"}]}"""
        f.body = pluginsBody(panels = panel("p", state = "ok", parts = """[{"type":"text","text":"Watch","tone":"warn"},$table]"""))
        val parts = (f.reader.read("acme", "app", "ja") as PluginsRead.Ready).answer.panels.single().parts
        assertEquals(Part.Text(null, "Watch", Tone.WARN), parts[0])
        assertEquals(Part.Table("Repos", listOf("Repo", "Alerts"), listOf(listOf("a", "0"), listOf("b", "3")), null, listOf(CellTone(0, 1, Tone.GOOD), CellTone(1, 1, Tone.WARN))), parts[1])
    }
}

private const val TEXT_PART = """{"type":"text","text":"All fine"}"""
private const val TEXT = "[$TEXT_PART]"

private fun rule(id: String, state: String = "ok", label: String = "No alert") =
    """{"rule":"$id","label":"$label","kind":"atMost","unit":"count","state":"$state"}"""

private fun panel(id: String, state: String = "ok", label: String = "Maintenance", reads: String = "alerts", rules: String = "", parts: String? = null) =
    """{"plugin":"$id","label":"$label","reads":"$reads","unit":"app","everySeconds":3600,"state":"$state","rules":[$rules]${parts?.let { ",\"parts\":$it" }.orEmpty()}}"""

internal fun pluginsBody(org: String = "acme", unit: String = "app", panels: String = panel("maintenance")) = """{"org":"$org","unit":"$unit","panels":[$panels]}"""

internal class PluginsFixture(guest: Boolean = false) {
    val paths = mutableListOf<String>()
    var status = 200
    var body = pluginsBody()
    var offline = false
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("other", "Other", emptyList())), emptyList(), guest)
    val reader = UnitPluginsClient(viewer) { path ->
        paths.add(path)
        if (offline) throw NodeFailure(Failure.TRANSPORT)
        NodeResponse(status, body)
    }
}
