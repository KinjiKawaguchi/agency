package agency.android.client.organization

import agency.android.client.*
import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class OrganizationReaderTest {
    @Test fun readsTheNodesUnitsAndPreservesOrderAndUnknowns() {
        val fixture = ChartFixture()
        val reader = fixture.client.organizations()
        assertEquals(listOf(OrganizationRef("acme", "Acme", isRoot = true)), reader.organizations)
        val chart = (reader.chart("acme") as ChartRead.Ready).chart
        assertEquals("acme", chart.org)
        assertEquals(listOf("product", "app", "studio"), chart.units.map { it.id })
        assertEquals(listOf("alice", "bob", "carol", "app-lead"), chart.members.map { it.id })
        assertEquals(2L, chart.units.first().waiting)
        assertNull(chart.units.last().waiting)
        assertEquals(listOf("product"), chart.members.first().heads)
        assertNull(chart.members.last().role)
        assertTrue(fixture.calls.all { it.second == null })
    }

    @Test fun capabilityAndGuestGateEvenWhenOrganizationsArePresent() {
        for (capable in listOf(false, true)) for (guest in listOf(false, true)) {
            val f = ChartFixture(capable = capable, guest = guest)
            val result = f.client.organizations().chart("acme")
            when { guest -> assertEquals(ChartRead.Denied, result)
                !capable -> assertEquals(ChartRead.Unsupported, result)
                else -> assertTrue(result is ChartRead.Ready) }
            assertEquals(if (capable && !guest) 1 else 0, f.chartCalls())
        }
    }

    @Test fun missingOldAndFutureShapesNeverPretendToBeAnEmptyTree() {
        for (shape in listOf(null, JsonPrimitive(1), JsonPrimitive(3))) {
            val f = ChartFixture(body = chartBody { if (shape == null) it - "shape" else it + ("shape" to shape) })
            assertEquals(ChartRead.Unsupported, f.client.organizations().chart("acme"))
        }
        val f = ChartFixture(body = """{"org":"acme","label":"Acme","version":1,"shape":2,"units":[],"members":[]}""")
        assertEquals(emptyList<ChartUnit>(), (f.client.organizations().chart("acme") as ChartRead.Ready).chart.units)
    }

    @Test fun refusesAnotherOrganizationsChartAndNeverCallsAnUnlistedPath() {
        val f = ChartFixture()
        val reader = f.client.organizations()
        assertEquals(ChartRead.Denied, reader.chart("other"))
        assertEquals(ChartRead.Failed(Failure.INVALID_INPUT), reader.chart("../acme"))
        assertEquals(0, f.chartCalls())
        val other = ChartFixture(body = chartBody { it + ("org" to JsonPrimitive("other")) })
        assertEquals(ChartRead.Failed(Failure.INVALID_RESPONSE), other.client.organizations().chart("acme"))
    }

    @Test fun refusedReadsStayQuietForTheSessionAndNeverHideAnotherOrg() {
        for (status in listOf(403, 404)) {
            val f = ChartFixture(status = status, twoOrgs = true)
            val reader = f.client.organizations()
            repeat(2) { assertEquals(ChartRead.Denied, reader.chart("acme")) }
            assertEquals(1, f.chartCalls())
            f.status = 200
            f.body = chartBody { it + ("org" to JsonPrimitive("other")) }
            assertTrue(reader.chart("other") is ChartRead.Ready)
        }
    }

    @Test fun signInAndFailedReadsRemainDistinctAndNeverExposeTheNodesText() {
        for (status in listOf(302, 401, 500, 503, 429)) {
            val f = ChartFixture(status = status, body = "private node failure")
            val result = f.client.organizations().chart("acme")
            assertEquals(ChartRead.Failed(if (status == 302 || status == 401) Failure.NOT_ADMITTED else Failure.REJECTED), result)
            assertFalse(result.toString().contains("private"))
        }
        val f = ChartFixture()
        val reader = f.client.organizations()
        f.offline = true
        assertEquals(ChartRead.Failed(Failure.TRANSPORT), reader.chart("acme"))
        f.offline = false
        assertTrue(reader.chart("acme") is ChartRead.Ready)
        assertEquals(2, f.chartCalls())
    }

    @Test fun claimantCannotReadTheAccountOrReachAChart() {
        val f = ChartFixture(meStatus = 403)
        try { f.client.organizations(); fail("A claimant must not receive an organization reader") }
        catch (failure: NodeFailure) { assertEquals(Failure.NOT_ADMITTED, failure.reason) }
        assertEquals(listOf("/api/about", "/api/me"), f.calls.map { it.first })
    }

    @Test fun malformedDocumentsAreFailedReadsAndMayBeReadAgain() {
        for (body in listOf("", "{", "null", "[]", "true")) {
            val f = ChartFixture(body = body)
            val reader = f.client.organizations()
            assertEquals(ChartRead.Failed(Failure.INVALID_RESPONSE), reader.chart("acme"))
            f.body = fixture("org-chart-in-units")
            assertTrue(reader.chart("acme") is ChartRead.Ready)
        }
    }

    @Test fun oneReadDoesNotFetchOtherOrgsOrContactTeamNodes() {
        val f = ChartFixture(twoOrgs = true)
        val reader = f.client.organizations()
        assertEquals(listOf("acme", "other"), reader.organizations.map { it.id })
        reader.chart("acme")
        assertEquals(listOf("/api/about", "/api/me", "/api/orgs/acme/chart"), f.calls.map { it.first })
    }
}

internal fun chartBody(change: (JsonObject) -> Map<String, JsonElement>): String =
    JsonObject(change(Json.parseToJsonElement(fixture("org-chart-in-units")).jsonObject)).toString()

internal class ChartFixture(capable: Boolean = true, guest: Boolean = false, twoOrgs: Boolean = false,
    var status: Int = 200, var body: String = fixture("org-chart-in-units"), meStatus: Int = 200) {
    val calls = mutableListOf<Pair<String, String?>>()
    var offline = false
    private val me = Json.parseToJsonElement(fixture("me")).jsonObject.let { me ->
        val orgs = me.getValue("orgs").jsonArray
        val all = if (twoOrgs) JsonArray(orgs + JsonObject(orgs.first().jsonObject + ("id" to JsonPrimitive("other")))) else orgs
        JsonObject(me + ("orgs" to all) + if (guest) mapOf("guest" to JsonNull) else emptyMap()).toString()
    }
    val client = NodeClient(NodeTransport { path, headers, posted ->
        calls.add(path to posted)
        assertEquals("1", headers["x-agency-client-api"])
        when (path) {
            "/api/about" -> NodeResponse(200, about.replace("deviceCustody", if (capable) "orgChart" else "deviceCustody"))
            "/api/me" -> NodeResponse(meStatus, me)
            else -> { if (offline) throw NodeFailure(Failure.TRANSPORT); NodeResponse(status, body) }
        }
    }, release)
    fun chartCalls() = calls.count { it.first.endsWith("/chart") }
}
