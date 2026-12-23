package agency.android.client.organization.targets

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.ChartKpi
import agency.android.client.organization.KpiUnit
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** What a target change sends and what each answer comes to: a held change is never a change made, and an answer that did not come is not known. */
class TargetChangeClientTest {
    @Test fun aGuestAndAnOrgThisNodeIsNotTheRootOfAreRefusedBeforeTheNetwork() {
        val guest = TargetFixture(guest = true)
        assertEquals(OrgChangeWrite.Refused(403, ""), guest.client.set("acme", "app", "activation", "41.5", "2027-03-31"))
        assertEquals(TargetChangesRead.Denied, guest.client.read("acme", "app"))
        val f = TargetFixture()
        assertEquals(OrgChangeWrite.Refused(403, ""), f.client.clear("member", "app", "activation"))
        assertEquals(OrgChangeWrite.Refused(403, ""), f.client.clear("unsaid", "app", "activation"))
        assertEquals(TargetChangesRead.Denied, f.client.read("member", "app"))
        assertEquals(TargetChangesRead.Denied, f.client.read("outside", "app"))
        assertTrue(guest.calls.isEmpty() && f.calls.isEmpty())
    }

    @Test fun whatTheNodeCannotTakeIsAFailureBeforeAnythingIsSent() {
        val f = TargetFixture()
        val bad = listOf(Triple("Activation", "41.5", "2027-03-31"), Triple("activation", "41.50", "2027-03-31"), Triple("activation", "-0", "2027-03-31"),
            Triple("activation", "041", "2027-03-31"), Triple("activation", "1e3", "2027-03-31"), Triple("activation", "1".repeat(16), "2027-03-31"),
            Triple("activation", "41.5", "2027-02-30"), Triple("activation", "41.5", "2027-3-31"), Triple("activation", "41.5", ""))
        for ((kpi, value, by) in bad) assertEquals("$kpi $value $by", OrgChangeWrite.Failed(Failure.INVALID_INPUT), f.client.set("acme", "app", kpi, value, by))
        assertEquals(OrgChangeWrite.Failed(Failure.INVALID_INPUT), f.client.clear("acme", "app", "a/b"))
        assertEquals(OrgChangeWrite.Failed(Failure.INVALID_INPUT), f.client.set("acme", "../app", "activation", "41.5", "2027-03-31"))
        assertTrue(f.calls.isEmpty())
    }

    @Test fun aSetSendsTheThreeFieldsAndAClearTheKpiOnTheirOwnPaths() {
        val f = TargetFixture()
        f.client.set("acme", "app", "activation", "-41.5", "2027-03-31")
        f.client.clear("acme", "app", "activation")
        assertEquals(listOf("session", """POST /api/orgs/acme/units/app/targets {"kpi":"activation","value":"-41.5","by":"2027-03-31"} fixture-token""",
            "session", """POST /api/orgs/acme/units/app/targets/clear {"kpi":"activation"} fixture-token"""), f.calls)
    }

    @Test fun a202IsHeldByItsHandleAndNeverAChangeMade() {
        val f = TargetFixture(); f.status = 202
        f.answer = """{"pending":"aB3_-x","message":"waits for the owner"}"""
        assertEquals(OrgChangeWrite.Held("aB3_-x"), f.client.set("acme", "app", "activation", "41.5", "2027-03-31"))
        for (body in listOf("""{"pending":"aB3","version":4}""", """{"pending":""}""", """{"pending":"a b"}""", """{"pending":4}""", """{"message":"x"}""", "null", "")) {
            f.answer = body
            assertEquals(body, OrgChangeWrite.NotKnown, f.client.clear("acme", "app", "activation"))
        }
    }

    @Test fun a200IsTheVersionSignedForTheOrgAndUnitAskedAndNoOther() {
        val f = TargetFixture(); f.status = 200
        f.answer = """{"org":"acme","unit":"app","version":7}"""
        assertEquals(OrgChangeWrite.Changed(7), f.client.set("acme", "app", "activation", "41.5", "2027-03-31"))
        for (body in listOf("""{"org":"other","unit":"app","version":7}""", """{"org":"acme","unit":"site","version":7}""", """{"org":"acme","unit":"app","version":"7"}""",
            """{"org":"acme","unit":"app","version":-1}""", """{"org":"acme","unit":"app"}""", "{}")) {
            f.answer = body
            assertEquals(body, OrgChangeWrite.NotKnown, f.client.set("acme", "app", "activation", "41.5", "2027-03-31"))
        }
    }

    @Test fun aSignInEndIsAFailureAndAnyOtherRefusalIsTheNodesAnswer() {
        val f = TargetFixture()
        for (status in listOf(302, 401)) { f.status = status; assertEquals(OrgChangeWrite.Failed(Failure.NOT_ADMITTED), f.client.clear("acme", "app", "activation")) }
        for (status in listOf(400, 403, 404, 409)) {
            f.status = status; f.answer = """{"error":"unit app has a target for activation already"}"""
            assertEquals(OrgChangeWrite.Refused(status, "unit app has a target for activation already"), f.client.clear("acme", "app", "activation"))
        }
        f.status = 429; assertEquals(OrgChangeWrite.Refused(429, ""), f.client.clear("acme", "app", "activation"))
        for (status in listOf(500, 503)) { f.status = status; assertEquals(OrgChangeWrite.NotKnown, f.client.clear("acme", "app", "activation")) }
        val after = TargetFixture(); after.sendFailure = Failure.TRANSPORT
        assertEquals("a write that may have gone out is not known", OrgChangeWrite.NotKnown, after.client.clear("acme", "app", "activation"))
    }

    @Test fun aReadGivesTheDefinitionsKpisAndOnlyThisUnitsTargetChanges() {
        val f = TargetFixture()
        val read = f.client.read("acme", "app") as TargetChangesRead.Ready
        assertEquals(listOf(ChartKpi("activation", "Activation", KpiUnit.PERCENT, null), ChartKpi("revenue", "Revenue", KpiUnit.MONEY, "JPY")), read.kpis)
        assertEquals(listOf(HeldTargetChange("h1", "activation", false, "41.5", "2027-03-31"), HeldTargetChange("h3", "revenue", true),
            HeldTargetChange("h6", "revenue", false, null, null)), read.held)
        assertEquals(listOf("GET /api/me", "GET /api/orgs/acme"), f.calls)
    }

    @Test fun eachStatusOfEitherReadMapsToItsAnswer() {
        val expected = listOf(301 to TargetChangesRead.Failed(Failure.NOT_ADMITTED), 302 to TargetChangesRead.Failed(Failure.NOT_ADMITTED),
            399 to TargetChangesRead.Failed(Failure.NOT_ADMITTED), 401 to TargetChangesRead.Failed(Failure.NOT_ADMITTED),
            403 to TargetChangesRead.Denied, 404 to TargetChangesRead.Denied,
            199 to TargetChangesRead.Failed(Failure.REJECTED), 300 to TargetChangesRead.Failed(Failure.NOT_ADMITTED), 400 to TargetChangesRead.Failed(Failure.REJECTED),
            402 to TargetChangesRead.Failed(Failure.REJECTED), 405 to TargetChangesRead.Failed(Failure.REJECTED), 429 to TargetChangesRead.Failed(Failure.REJECTED),
            500 to TargetChangesRead.Failed(Failure.REJECTED), 503 to TargetChangesRead.Failed(Failure.REJECTED))
        for ((status, answer) in expected) {
            val me = TargetFixture(); me.readStatus = status
            assertEquals("/api/me $status", answer, me.client.read("acme", "app"))
            assertEquals("the definition is not asked after /api/me $status", listOf("GET /api/me"), me.calls)
            val definition = TargetFixture(); definition.definitionStatus = status
            assertEquals("definition $status", answer, definition.client.read("acme", "app"))
        }
        for (status in listOf(200, 204, 299)) {
            val f = TargetFixture(); f.readStatus = status
            assertTrue("$status", f.client.read("acme", "app") is TargetChangesRead.Ready)
        }
    }

    @Test fun aReadIsDeniedWhenTheNodeNoLongerSaysThisIsTheOwnerOfTheRoot() {
        for (me in listOf("""{"account":{"id":"o","label":"O"},"orgs":[{"id":"acme","label":"Acme","teams":[],"isRoot":false}]}""",
            """{"account":{"id":"o","label":"O"},"orgs":[{"id":"acme","label":"Acme","teams":[]}]}""",
            """{"guest":{},"account":{"id":"o","label":"O"},"orgs":[{"id":"acme","label":"Acme","teams":[],"isRoot":true}]}""")) {
            val f = TargetFixture(); f.me = me
            assertEquals(me, TargetChangesRead.Denied, f.client.read("acme", "app"))
            assertEquals("the definition is not asked for", listOf("GET /api/me"), f.calls)
        }
        val refused = TargetFixture(); refused.readStatus = 403
        assertEquals(TargetChangesRead.Denied, refused.client.read("acme", "app"))
        val ended = TargetFixture(); ended.readStatus = 401
        assertEquals(TargetChangesRead.Failed(Failure.NOT_ADMITTED), ended.client.read("acme", "app"))
        val broken = TargetFixture(); broken.definition = """{"kpis":{}}"""
        assertEquals(TargetChangesRead.Failed(Failure.INVALID_RESPONSE), broken.client.read("acme", "app"))
    }
}

private const val ME = """{"account":{"id":"owner","label":"Owner"},"orgs":[{"id":"acme","label":"Acme","teams":[],"isRoot":true}],"rootChanges":[
  {"id":"h1","org":"acme","kind":"setTarget","what":"x","receivedAt":"2026-12-18T00:00:00Z","unit":"app","kpi":"activation","value":"41.5","by":"2027-03-31"},
  {"id":"h2","org":"acme","kind":"setTarget","what":"x","receivedAt":"2026-12-18T00:00:00Z","unit":"site","kpi":"activation","value":"3","by":"2027-03-31"},
  {"id":"h3","org":"acme","kind":"clearTarget","what":"x","receivedAt":"2026-12-18T00:00:00Z","unit":"app","kpi":"revenue"},
  {"id":"h4","org":"acme","kind":"setAim","what":"x","receivedAt":"2026-12-18T00:00:00Z","team":"app","kpi":"activation","epic":"app#1"},
  {"id":"h5","org":"other","kind":"clearTarget","what":"x","receivedAt":"2026-12-18T00:00:00Z","unit":"app","kpi":"revenue"},
  {"id":"h6","org":"acme","kind":"setTarget","what":"x","receivedAt":"2026-12-18T00:00:00Z","unit":"app","kpi":"revenue","value":"41.50","by":"tomorrow"}]}"""

private const val DEFINITION = """{"org":"acme","version":3,"kpis":[
  {"id":"activation","label":"Activation","kind":"product","unit":"percent","goodWhen":"higher"},
  {"id":"revenue","label":"Revenue","kind":"business","unit":"money","currency":"JPY","goodWhen":"higher"}]}"""

private class TargetFixture(guest: Boolean = false) {
    val calls = mutableListOf<String>()
    var status = 202
    var answer = """{"pending":"handle","message":"m"}"""
    var me = ME
    var definition = DEFINITION
    var readStatus = 200
    var definitionStatus: Int? = null
    var sendFailure: Failure? = null
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList(), isRoot = true), Org("member", "Member", emptyList(), isRoot = false),
        Org("unsaid", "Unsaid", emptyList())), emptyList(), guest)
    val client = TargetChangeClient(viewer, { path ->
        calls += "GET $path"
        if (path == "/api/me") NodeResponse(readStatus, me) else NodeResponse(definitionStatus ?: readStatus, definition)
    }, object : WriteChannel {
        override fun session(): NodeResponse { calls += "session"; return NodeResponse(200, """{"writeToken":"fixture-token"}""") }
        override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
            calls += "$method $path ${body ?: "-"} $token"
            sendFailure?.let { throw NodeFailure(it) }
            return NodeResponse(status, answer)
        }
    })
}
