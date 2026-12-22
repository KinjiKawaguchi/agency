package agency.android.client.organization.custody

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.OrganizationClient
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.readChart
import org.junit.Assert.*
import org.junit.Test

/** Who may write to a team's agents: what is sent, what each answer comes to, which held change is this team's, and what the chart says the org says. */
class TalkCustodyClientTest {
    @Test fun onlyAMembersSessionTowardANodeThatTakesTheChangeHasIt() {
        val channel = object : WriteChannel {
            override fun session() = NodeResponse(200, "{}")
            override fun send(method: HttpMethod, path: String, token: String, body: String?) = NodeResponse(202, "{}")
        }
        fun has(capabilities: Set<String>, guest: Boolean, write: WriteChannel?) = OrganizationClient(capabilities,
            Me(Account("owner", "Owner"), emptyList(), emptyList(), guest), write) { NodeResponse(200, "{}") }.unitPage.talkCustody != null
        assertTrue(has(setOf("talkCustodyChanges"), false, channel))
        assertFalse(has(setOf("teamTalkCustody", "targetChanges"), false, channel))
        assertFalse(has(setOf("talkCustodyChanges"), true, channel))
        assertFalse(has(setOf("talkCustodyChanges"), false, null))
    }

    @Test fun aGuestAndAnOrgThisNodeIsNotTheRootOfAreOfferedNothingAndReachNoNetwork() {
        val guest = CustodyFixture(guest = true)
        val owner = CustodyFixture()
        assertFalse(guest.client.isOffered("acme"))
        assertFalse(owner.client.isOffered("member"))
        assertTrue(owner.client.isOffered("acme"))
        assertEquals(TalkCustodyRead.Denied, guest.client.read("acme", "app"))
        assertEquals(TalkCustodyRead.Denied, owner.client.read("member", "app"))
        assertEquals(OrgChangeWrite.Refused(403, ""), guest.client.set("acme", "app", true))
        assertEquals(OrgChangeWrite.Refused(403, ""), owner.client.set("member", "app", true))
        assertTrue(guest.calls.isEmpty() && owner.calls.isEmpty())
    }

    @Test fun browsersTooSendsBothAndHardwareOnlyTheOne() {
        val f = CustodyFixture()
        f.client.set("acme", "app", true)
        f.client.set("acme", "app", false)
        assertEquals(listOf("session", """POST /api/orgs/acme/teams/app/talk-custody {"custody":["hardware","browser"]} fixture-token""",
            "session", """POST /api/orgs/acme/teams/app/talk-custody {"custody":["hardware"]} fixture-token"""), f.calls)
        assertEquals(OrgChangeWrite.Failed(Failure.INVALID_INPUT), f.client.set("acme", "../app", true))
    }

    @Test fun aHeldChangeIsNeverOneMadeAndA200IsForTheOrgAndTeamAsked() {
        val f = CustodyFixture()
        assertEquals(OrgChangeWrite.Held("handle"), f.client.set("acme", "app", true))
        f.status = 200
        f.answer = """{"org":"acme","team":"app","version":7}"""
        assertEquals(OrgChangeWrite.Changed(7), f.client.set("acme", "app", false))
        for (body in listOf("""{"org":"acme","team":"site","version":7}""", """{"org":"other","team":"app","version":7}""", """{"org":"acme","team":"app"}""")) {
            f.answer = body
            assertEquals(body, OrgChangeWrite.NotKnown, f.client.set("acme", "app", false))
        }
    }

    @Test fun aBusyNodeSaysItDidNotTakeTheRequestAndAnyOtherServerErrorSaysNothing() {
        val f = CustodyFixture()
        f.status = 503
        assertEquals(OrgChangeWrite.Refused(503, ""), f.client.set("acme", "app", true))
        f.status = 500
        assertEquals(OrgChangeWrite.NotKnown, f.client.set("acme", "app", true))
        f.status = 409; f.answer = """{"error":"team app lets browsers write already"}"""
        assertEquals(OrgChangeWrite.Refused(409, "team app lets browsers write already"), f.client.set("acme", "app", true))
    }

    @Test fun theNewestHeldChangeOfThisOrgAndTeamIsTheOneThatWaits() {
        val f = CustodyFixture()
        f.me = me(change("1", "acme", "app", "setTalkCustody", """["hardware","browser"]"""), change("2", "acme", "app", "setTalkCustody", """["hardware"]"""),
            change("3", "acme", "site", "setTalkCustody", """["hardware"]"""), change("4", "member", "app", "setTalkCustody", """["hardware"]"""),
            change("5", "acme", "app", "setTarget", """["hardware","browser"]"""))
        assertEquals(TalkCustodyRead.Ready(HeldTalkCustody("2", false)), f.client.read("acme", "app"))
        f.me = me(change("1", "acme", "app", "setTalkCustody", """["hardware","browser"]"""))
        assertEquals(TalkCustodyRead.Ready(HeldTalkCustody("1", true)), f.client.read("acme", "app"))
        f.me = me(change("1", "acme", "app", "setTalkCustody", null))
        assertEquals("a list not read says neither way", TalkCustodyRead.Ready(HeldTalkCustody("1", null)), f.client.read("acme", "app"))
        f.me = me()
        assertEquals(TalkCustodyRead.Ready(null), f.client.read("acme", "app"))
    }

    @Test fun aNodeThatNoLongerSaysRootOrSaysNoOffersNothingAndAnEndedSignInIsAFailure() {
        val f = CustodyFixture()
        f.me = """{"orgs":[{"id":"acme","isRoot":false}]}"""
        assertEquals(TalkCustodyRead.Denied, f.client.read("acme", "app"))
        f.readStatus = 403
        assertEquals(TalkCustodyRead.Denied, f.client.read("acme", "app"))
        f.readStatus = 401
        assertEquals(TalkCustodyRead.Failed(Failure.NOT_ADMITTED), f.client.read("acme", "app"))
        f.readStatus = 500
        assertEquals(TalkCustodyRead.Failed(Failure.REJECTED), f.client.read("acme", "app"))
    }

    @Test fun theChartTellsAnOrgThatSaysNothingFromOneThatListsAndLeavesOutWhatIsNotKnown() {
        fun custody(team: String) = readChart("""{"org":"acme","label":"Acme","version":1,"units":[{"id":"app","label":"App","team":$team,"holds":{"people":0,"agents":0}}],"members":[]}""")
            .units.single().team!!.talkCustody
        assertNull(custody("""{"node":"n"}"""))
        assertEquals(emptyList<String>(), custody("""{"node":"n","talkCustody":[]}"""))
        assertEquals(listOf("hardware", "browser"), custody("""{"node":"n","talkCustody":["browser","later","hardware"]}"""))
        assertThrows(NodeFailure::class.java) { custody("""{"node":"n","talkCustody":"browser"}""") }
        assertFalse(letsBrowsersWrite(null))
        assertFalse(letsBrowsersWrite(listOf("hardware")))
        assertTrue(letsBrowsersWrite(listOf("hardware", "browser")))
    }
}

private fun change(id: String, org: String, team: String, kind: String, custody: String?) =
    """{"id":"$id","org":"$org","team":"$team","kind":"$kind","what":"words","receivedAt":"2026-12-22T00:00:00Z"${custody?.let { ""","custody":$it""" }.orEmpty()}}"""

private fun me(vararg changes: String) = """{"orgs":[{"id":"acme","isRoot":true}],"rootChanges":[${changes.joinToString(",")}]}"""

private class CustodyFixture(guest: Boolean = false) {
    val calls = mutableListOf<String>()
    var status = 202
    var answer = """{"pending":"handle","message":"m"}"""
    var me = me()
    var readStatus = 200
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList(), isRoot = true), Org("member", "Member", emptyList(), isRoot = false)), emptyList(), guest)
    val client = TalkCustodyClient(viewer, { path -> calls += "GET $path"; NodeResponse(readStatus, me) }, object : WriteChannel {
        override fun session(): NodeResponse { calls += "session"; return NodeResponse(200, """{"writeToken":"fixture-token"}""") }
        override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
            calls += "$method $path ${body ?: "-"} $token"
            return NodeResponse(status, answer)
        }
    })
}
