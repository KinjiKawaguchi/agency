package agency.android.client.organization.outcomes

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.OrganizationClient
import org.junit.Assert.*
import org.junit.Test

class OutcomesFactoryCriteriaTest {
    @Test fun organizationDiscoveryKeepsChartSupportApartFromOwnerNumbers() {
        val paths = mutableListOf<String>()
        val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList())), emptyList(), false)
        for (caps in listOf(emptySet(), setOf("unitTargets"), setOf("outcomes"), setOf("unitTargets", "outcomes"))) {
            val organizations = OrganizationClient(caps, viewer) { path -> paths.add(path); NodeResponse(200, outcomesBody()) }
            assertEquals("unitTargets" in caps, organizations.targetsSupported)
            val result = organizations.outcomes!!.read("acme")
            if ("outcomes" in caps) assertTrue(result is OutcomesRead.Ready) else assertEquals(OutcomesRead.Denied, result)
        }
        assertEquals(List(2) { "/api/orgs/acme/outcomes?days=90" }, paths)
    }
}
