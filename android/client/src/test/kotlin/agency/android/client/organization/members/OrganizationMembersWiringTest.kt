package agency.android.client.organization.members

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.OrganizationClient
import org.junit.Assert.*
import org.junit.Test

class OrganizationMembersWiringTest {
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList())), emptyList(), false)
    private val answer = """{"org":"acme","members":[],"seats":[],"externals":[]}"""

    @Test fun theReaderIsThereOnlyForANodeThatServesThePeople() {
        assertNull(OrganizationClient(emptySet(), viewer) { NodeResponse(404, "") }.members)
        assertNull(OrganizationClient(setOf("orgChart", "plugins"), viewer) { NodeResponse(404, "") }.members)
        val asked = mutableListOf<String>()
        val reader = OrganizationClient(setOf("members"), viewer) { path -> asked += path; NodeResponse(200, answer) }.members
        assertTrue(reader!!.read("acme") is MembersRead.Ready)
        assertEquals(listOf("/api/orgs/acme/members"), asked)
    }

    private fun chart(shape: Int) = """{"org":"acme","label":"Acme","version":1,"shape":$shape,"units":[],"members":[
        {"id":"alice","label":"Alice","kind":"person","role":"member","heads":[]},
        {"id":"helper","label":"Helper","kind":"agent","heads":[]},
        {"id":"writer","label":"Writer","kind":"agent","heads":[]}]}"""

    private fun read(capabilities: Set<String>, chart: NodeResponse): Pair<OrgPeople, List<String>> {
        val asked = mutableListOf<String>()
        val client = OrganizationClient(capabilities, viewer) { path -> asked += path; if (path.endsWith("/chart")) chart else NodeResponse(200, answer) }
        return (client.members!!.read("acme") as MembersRead.Ready).people to asked
    }

    @Test fun theAgentsAreCountedFromTheChartOfAnOrgWrittenInUnits() {
        val (people, asked) = read(setOf("members", "orgChart"), NodeResponse(200, chart(2)))
        assertEquals(2, people.agents)
        assertEquals(listOf("/api/orgs/acme/members", "/api/orgs/acme/chart"), asked)
    }

    @Test fun anOrgNotWrittenInUnitsOrWithNoChartHasNoCountOfAgentsRatherThanNone() {
        assertNull(read(setOf("members", "orgChart"), NodeResponse(200, chart(1))).first.agents)
        assertNull(read(setOf("members", "orgChart"), NodeResponse(500, "")).first.agents)
        assertNull(read(setOf("members"), NodeResponse(200, chart(2))).first.agents)
    }

    @Test fun theUnitsAreNamedFromTheChartAndAreNotKnownWithoutIt() {
        val drawn = chart(2).replace("\"units\":[]", """"units":[{"id":"dev","label":"Development","holds":{"people":0,"agents":0}}]""")
        assertEquals(mapOf("dev" to "Development"), read(setOf("members", "orgChart"), NodeResponse(200, drawn)).first.unitLabels)
        assertNull(read(setOf("members", "orgChart"), NodeResponse(500, "")).first.unitLabels)
        assertNull(read(setOf("members"), NodeResponse(200, drawn)).first.unitLabels)
    }

    @Test fun aSeatKeepsTheUnitItIsPlacedIn() {
        val listed = """{"org":"acme","members":[],"seats":[{"id":"dan","label":"Dan","unit":"dev","askAbout":[],"answeredBy":[]},{"id":"eve","label":"Eve","askAbout":[],"answeredBy":[]}],"externals":[]}"""
        val client = OrganizationClient(setOf("members"), viewer) { NodeResponse(200, listed) }
        assertEquals(listOf("dev", null), (client.members!!.read("acme") as MembersRead.Ready).people.seats.map { it.unit })
    }

    @Test fun theChartIsNotAskedForPeopleThatCannotBeRead() {
        val asked = mutableListOf<String>()
        val client = OrganizationClient(setOf("members", "orgChart"), viewer) { path -> asked += path; NodeResponse(403, "") }
        assertEquals(MembersRead.Denied, client.members!!.read("acme"))
        assertEquals(listOf("/api/orgs/acme/members"), asked)
    }

    @Test fun theAccountsThatOnlyRunTeamsAreReadApartFromThePeople() {
        val listed = """{"org":"acme","members":[],"seats":[],"externals":[],"nodes":[{"id":"host","label":"Host","account":"host"}]}"""
        val client = OrganizationClient(setOf("members"), viewer) { NodeResponse(200, listed) }
        assertEquals(listOf(MemberNode("host", "Host")), (client.members!!.read("acme") as MembersRead.Ready).people.nodes)
        val twice = listed.replace("}]}", "},{\"id\":\"host\",\"label\":\"Again\"}]}")
        assertTrue(OrganizationClient(setOf("members"), viewer) { NodeResponse(200, twice) }.members!!.read("acme") is MembersRead.Failed)
    }
}
