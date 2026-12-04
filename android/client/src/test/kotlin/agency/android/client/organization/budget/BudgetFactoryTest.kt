package agency.android.client.organization.budget

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.OrganizationClient
import org.junit.Assert.*
import org.junit.Test

class BudgetFactoryTest {
    @Test fun organizationDiscoverySuppliesAllBudgetReadsThroughItsHomeTransport() {
        val paths = mutableListOf<String>()
        val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList())), emptyList(), false)
        val organizations = OrganizationClient(setOf("unitBudgets", "budget", "orgProgress"), viewer) { path ->
            paths.add(path)
            NodeResponse(200, when { "/teams/" in path -> teamBody(); "/progress" in path -> fundingBody(); else -> unitsBody() })
        }
        val source = organizations.unitBudgets!!
        assertTrue(source.units("acme") is BudgetRead.Ready)
        assertTrue(source.team("acme", "app") is BudgetRead.Ready)
        assertTrue(source.funding("acme") is BudgetRead.Ready)
        assertEquals(listOf("/api/orgs/acme/budget", "/api/orgs/acme/teams/app/budget", "/api/orgs/acme/progress?days=7"), paths)
    }
}
