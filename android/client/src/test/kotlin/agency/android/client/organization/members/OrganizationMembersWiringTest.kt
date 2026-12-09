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
}
