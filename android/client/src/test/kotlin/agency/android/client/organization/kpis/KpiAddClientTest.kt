package agency.android.client.organization.kpis

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.changes.OrgChangeWrite
import org.junit.Assert.*
import org.junit.Test

/** What an added KPI sends and what each answer comes to: its id is made from what the owner said of it, and a held change is never one made. */
class KpiAddClientTest {
    private val signUps = NewKpi("Sign-ups", NewKpiUnit.COUNT, isHigherBetter = true)

    @Test fun whatTheOwnerSaysIsSentWithAnIdMadeFromIt() {
        val f = KpiFixture()
        f.client.add("acme", signUps)
        f.client.add("acme", NewKpi("Revenue", NewKpiUnit.USD, isHigherBetter = true))
        assertEquals(listOf(
            "session", """POST /api/orgs/acme/kpis {"id":"kpi-0a713f514a07","label":"Sign-ups","kind":"product","unit":"count","goodWhen":"higher"} fixture-token""",
            "session", """POST /api/orgs/acme/kpis {"id":"kpi-0a8bb6fbc49b","label":"Revenue","kind":"business","unit":"money","currency":"USD","goodWhen":"higher"} fixture-token""",
        ), f.calls)
    }

    @Test fun eachUnitAndDirectionIsSaidInTheNodesWords() {
        fun said(unit: NewKpiUnit, isHigherBetter: Boolean) = kpiBody(NewKpi("A", unit, isHigherBetter)).toString().substringAfter(""""label":"A",""")
        assertEquals(""""kind":"product","unit":"percent","goodWhen":"lower"}""", said(NewKpiUnit.PERCENT, false))
        assertEquals(""""kind":"product","unit":"seconds","goodWhen":"higher"}""", said(NewKpiUnit.SECONDS, true))
    }

    @Test fun theSameKpiHasTheSameIdAndAnyDifferenceAnotherOne() {
        assertEquals(kpiIdOf(signUps), kpiIdOf(signUps.copy()))
        val others = listOf(signUps.copy(label = "Sign ups"), signUps.copy(unit = NewKpiUnit.PERCENT), signUps.copy(isHigherBetter = false))
        assertEquals(4, (others + signUps).map(::kpiIdOf).toSet().size)
        assertTrue(kpiIdOf(signUps).matches(ID_FORM))
    }

    @Test fun aGuestAndAnOrgThisNodeIsNotTheRootOfAreRefusedBeforeTheNetwork() {
        val guest = KpiFixture(guest = true)
        assertEquals(OrgChangeWrite.Refused(403, ""), guest.client.add("acme", signUps))
        assertEquals(HeldKpisRead.Denied, guest.client.held("acme"))
        val f = KpiFixture()
        assertEquals(OrgChangeWrite.Refused(403, ""), f.client.add("member", signUps))
        assertEquals(HeldKpisRead.Denied, f.client.held("member"))
        assertTrue(guest.calls.isEmpty() && f.calls.isEmpty())
    }

    @Test fun aNameTheNodeCannotTakeAndAnOrgThatIsNoIdAreFailuresBeforeAnythingIsSent() {
        val f = KpiFixture()
        for (label in listOf("", "   ", "a".repeat(81))) assertEquals(label, OrgChangeWrite.Failed(Failure.INVALID_INPUT), f.client.add("acme", signUps.copy(label = label)))
        assertEquals(OrgChangeWrite.Failed(Failure.INVALID_INPUT), f.client.add("../acme", signUps))
        assertEquals(HeldKpisRead.Failed(Failure.INVALID_INPUT), f.client.held("../acme"))
        assertTrue(f.calls.isEmpty())
        assertTrue(isKpiLabel("a".repeat(80)))
        assertTrue("characters, not UTF-16 units", isKpiLabel("\uD83D\uDCC8".repeat(80)))
    }

    @Test fun a200IsTheVersionSignedForTheOrgAndKpiAskedAndNoOther() {
        val f = KpiFixture(); f.status = 200
        f.answer = """{"org":"acme","kpi":"kpi-0a713f514a07","version":7}"""
        assertEquals(OrgChangeWrite.Changed(7), f.client.add("acme", signUps))
        for (body in listOf("""{"org":"other","kpi":"kpi-0a713f514a07","version":7}""", """{"org":"acme","kpi":"signups","version":7}""", "{}")) {
            f.answer = body
            assertEquals(body, OrgChangeWrite.NotKnown, f.client.add("acme", signUps))
        }
        f.status = 202; f.answer = """{"pending":"aB3_-x","message":"waits for the owner"}"""
        assertEquals(OrgChangeWrite.Held("aB3_-x"), f.client.add("acme", signUps))
    }

    @Test fun theHeldKpisAreThisOrgsAddedOnesThatAreNamed() {
        val f = KpiFixture()
        assertEquals(HeldKpisRead.Ready(listOf(HeldKpi("h1", "Sign-ups"), HeldKpi("h5", "Revenue"))), f.client.held("acme"))
        assertEquals(listOf("GET /api/me"), f.calls)
    }

    @Test fun aReadTheNodeRefusesOrFailsSaysSo() {
        val refused = KpiFixture(); refused.readStatus = 403
        assertEquals(HeldKpisRead.Denied, refused.client.held("acme"))
        val ended = KpiFixture(); ended.readStatus = 401
        assertEquals(HeldKpisRead.Failed(Failure.NOT_ADMITTED), ended.client.held("acme"))
        val broken = KpiFixture(); broken.me = "[]"
        assertEquals(HeldKpisRead.Failed(Failure.INVALID_RESPONSE), broken.client.held("acme"))
    }
}

private const val ME = """{"account":{"id":"owner","label":"Owner"},"orgs":[{"id":"acme","label":"Acme","teams":[],"isRoot":true}],"rootChanges":[
  {"id":"h1","org":"acme","kind":"addKpi","what":"x","receivedAt":"2026-12-23T00:00:00Z","newKpi":{"id":"kpi-1","label":"Sign-ups","unit":"count"}},
  {"id":"h2","org":"other","kind":"addKpi","what":"x","receivedAt":"2026-12-23T00:00:00Z","newKpi":{"label":"Elsewhere"}},
  {"id":"h3","org":"acme","kind":"addKpi","what":"x","receivedAt":"2026-12-23T00:00:00Z","newKpi":"signups"},
  {"id":"h4","org":"acme","kind":"addKpi","what":"x","receivedAt":"2026-12-23T00:00:00Z","newKpi":{"label":""}},
  {"id":"h5","org":"acme","kind":"addKpi","what":"x","receivedAt":"2026-12-23T00:00:00Z","newKpi":{"label":"Revenue"}},
  {"id":"h6","org":"acme","kind":"setTarget","what":"x","receivedAt":"2026-12-23T00:00:00Z","unit":"app","kpi":"activation"}]}"""

private class KpiFixture(guest: Boolean = false) {
    val calls = mutableListOf<String>()
    var status = 202
    var answer = """{"pending":"handle","message":"m"}"""
    var me = ME
    var readStatus = 200
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList(), isRoot = true), Org("member", "Member", emptyList(), isRoot = false)),
        emptyList(), guest)
    val client = KpiAddClient(viewer, { path -> calls += "GET $path"; NodeResponse(readStatus, me) }, object : WriteChannel {
        override fun session(): NodeResponse { calls += "session"; return NodeResponse(200, """{"writeToken":"fixture-token"}""") }
        override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
            calls += "$method $path ${body ?: "-"} $token"
            return NodeResponse(status, answer)
        }
    })
}
