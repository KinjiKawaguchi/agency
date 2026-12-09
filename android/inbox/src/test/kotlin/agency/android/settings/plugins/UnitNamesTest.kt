package agency.android.settings.plugins

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.*
import org.junit.Assert.*
import org.junit.Test

/** The names of the units a plugin is attached to: read from the charts of the orgs the account lists, once each, and never a reason to leave the plugins out. */
class UnitNamesTest {
    private fun chart(org: String, vararg units: Pair<String, String>) = OrganizationChart(org, org.uppercase(), 1, 2, null, null,
        units.map { (id, label) -> ChartUnit(id, label, null, null, null, ChartHolds(0, 0), null, null) }, emptyList())

    private class Orgs(vararg ids: String, private val answers: Map<String, ChartRead>) : Organizations {
        val asked = mutableListOf<String>()
        override val account = "owner"
        override val isGuest = false
        override val organizations = ids.map { OrganizationRef(it, it.uppercase() + " label") }
        override fun chart(org: String): ChartRead { asked += org; return answers[org] ?: ChartRead.Denied }
    }

    @Test fun aUnitIsDrawnByTheNameItsOrgsChartGivesItAndTheOrgsNameBeforeItOnlyWhenAsked() {
        val orgs = Orgs("acme", "globex", answers = mapOf("acme" to ChartRead.Ready(chart("acme", "app" to "Application")), "globex" to ChartRead.Ready(chart("globex", "site" to "Site"))))
        val names = readUnitNames(setOf("acme", "globex")) { orgs }
        assertEquals("Application", names.label("acme", "app", false))
        assertEquals("ACME label / Application", names.label("acme", "app", true))
        assertEquals("GLOBEX label / Site", names.label("globex", "site", true))
    }

    @Test fun aUnitTheChartDoesNotNameOrAChartThatCouldNotBeReadIsDrawnByItsId() {
        val orgs = Orgs("acme", "globex", answers = mapOf("acme" to ChartRead.Ready(chart("acme", "app" to "Application")), "globex" to ChartRead.Failed(Failure.TRANSPORT)))
        val names = readUnitNames(setOf("acme", "globex")) { orgs }
        assertEquals("other", names.label("acme", "other", false))
        assertEquals("site", names.label("globex", "site", false))
        assertEquals("GLOBEX label / site", names.label("globex", "site", true))
        assertEquals("a refused chart gives none", "site", readUnitNames(setOf("globex")) { Orgs("globex", answers = mapOf("globex" to ChartRead.Denied)) }.label("globex", "site", false))
        assertEquals("unsupported", "site", readUnitNames(setOf("globex")) { Orgs("globex", answers = mapOf("globex" to ChartRead.Unsupported)) }.label("globex", "site", false))
    }

    @Test fun onlyTheOrgsTheAccountListsAreAskedAndEachOnce() {
        val orgs = Orgs("acme", answers = mapOf("acme" to ChartRead.Ready(chart("acme", "app" to "Application"))))
        readUnitNames(setOf("acme", "stranger", "../x")) { orgs }
        assertEquals(listOf("acme"), orgs.asked)
    }

    @Test fun anOrgNameAndAUnitNameAreMadePrintableAndCut() {
        val orgs = Orgs("acme", answers = mapOf("acme" to ChartRead.Ready(chart("acme", "app" to "A‮B", "long" to "x".repeat(300)))))
        val names = readUnitNames(setOf("acme")) { orgs }
        assertEquals("A?B", names.label("acme", "app", false))
        assertEquals(200, names.label("acme", "long", false).length)
    }

    @Test fun noOrganizationsOrALoaderThatFailsGivesNoNamesAndNoFailure() {
        assertEquals("app", readUnitNames(setOf("acme")) { null }.label("acme", "app", false))
        assertEquals("app", readUnitNames(setOf("acme")) { throw NodeFailure(Failure.TRANSPORT) }.label("acme", "app", false))
    }
}
