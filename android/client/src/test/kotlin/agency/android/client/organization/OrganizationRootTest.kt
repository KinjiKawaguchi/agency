package agency.android.client.organization

import agency.android.client.fixtureClient
import agency.android.client.fixture
import agency.android.client.inbox.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Whether the viewer's node holds an org's root key is the node's word: absent is not known, never `false`. */
class OrganizationRootTest {
    @Test fun theNodesWordReachesTheOrgsRefAndAnAbsentWordIsNotKnown() {
        assertEquals(listOf(true), fixtureClient(me = fixture("me")).inbox().me.orgs.map { it.isRoot })
        assertEquals(listOf(false), fixtureClient(me = fixture("me-member")).inbox().me.orgs.map { it.isRoot })
        val absent = fixture("me").replace(Regex("\"isRoot\"\\s*:\\s*true,?"), "")
        assertEquals(listOf<Boolean?>(null), fixtureClient(me = absent).inbox().me.orgs.map { it.isRoot })
    }

    @Test fun theRefsOfTheOrganizationsCarryIt() {
        val viewer = Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", emptyList(), true), Org("lab", "Lab", emptyList(), false),
            Org("old", "Old", emptyList())), emptyList(), false)
        val client = OrganizationClient(emptySet(), viewer) { error("no read") }
        assertEquals(listOf<Boolean?>(true, false, null), client.organizations.map { it.isRoot })
        assertNull(OrganizationRef("x", "X").isRoot)
    }
}
