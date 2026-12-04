package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.node.Failure
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2267. */
@org.junit.Ignore("#2267: unit State display implementation")
class UnitFeedTest {
    @Test fun subtreeIncludesItsTeamsOnlyAndTerminatesOnCyclesAndDuplicates() {
        val units = listOf(unit("root"), unit("app", "root", true), unit("child", "app", true),
            unit("other", null, true), unit("root", "child"))
        assertEquals(listOf("app", "child"), teamsUnder(chart(units), "root").map { it.id })
        assertEquals(emptyList<ChartUnit>(), teamsUnder(chart(units), "missing"))
    }
    @Test fun aFailedRefreshKeepsReadEventsButNotAnEmptyClaim() {
        val first = FlowReading().answered(UnitRead.Ready(page(event("one"))))
        val failed = first.answered(UnitRead.Failed(Failure.TRANSPORT))
        assertEquals(listOf("one"), failed.events.map { it.id })
        assertTrue(failed.answer is UnitRead.Failed)
        assertEquals(emptyList<UnitEvent>(), FlowReading().answered(UnitRead.Failed(Failure.TRANSPORT)).events)
    }
    @Test fun refusalErasesPriorEventsAndMarksTheFeedAsStopped() {
        val first = FlowReading().answered(UnitRead.Ready(page(event("one"))))
        val denied = first.answered(UnitRead.Denied)
        assertTrue(denied.events.isEmpty()); assertTrue(denied.stopped)
        assertFalse(first.answered(UnitRead.Unavailable).stopped)
    }
    @Test fun overlappingPagesDedupeWithinTheTeamAndKeepTheNewestThousand() {
        val first = FlowReading().answered(UnitRead.Ready(page(event("one"))))
        val second = first.answered(UnitRead.Ready(page(event("one"), event("two"))))
        assertEquals(listOf("one", "two"), second.events.map { it.id })
        val large = FlowReading().answered(UnitRead.Ready(page(*(0..1100).map { event("e-$it") }.toTypedArray())))
        assertEquals(1000, large.events.size); assertEquals("e-1100", large.events.last().id)
    }
    @Test fun unknownAgentsNeverBorrowAnotherTeamsStateAndAreNotSortedAsIdle() {
        val chart = chart(listOf(unit("app", team = true), unit("other", team = true))).copy(members = listOf(
            member("a", "app"), member("b", "app"), member("c", "other")))
        val readings = mapOf("app" to UnitRead.Ready(listOf(AgentState("b", "same", "idle", null, ""))),
            "other" to UnitRead.Ready(listOf(AgentState("a", "same", "working", null, ""))))
        val rows = agentsUnder(chart, "app", readings)
        assertEquals(listOf("b", "a"), rows.map { it.member.id })
        assertNull(rows.last().state)
    }
    private fun unit(id: String, parent: String? = null, team: Boolean = false) =
        ChartUnit(id, id, parent, null, if (team) ChartTeam("node") else null, ChartHolds(0, 0), null, null)
    private fun member(id: String, team: String) = ChartMember(id, id, ChartMemberKind.AGENT, null, team, null, emptyList(), team)
    private fun chart(units: List<ChartUnit>) = OrganizationChart("acme", "Acme", 1, 2, null, null, units, emptyList())
    private fun event(id: String) = UnitEvent.Message(id, "2026-12-04T10:00:00Z", "a", "b", "")
    private fun page(vararg events: UnitEvent) = ActivityPage("2026-12-04T11:00:00Z", events.toList(), false, "2026-12-04T11:00:00Z")
}
