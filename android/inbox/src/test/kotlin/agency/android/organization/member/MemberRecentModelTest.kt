package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.ChartTeam
import agency.android.client.organization.state.ActivityPage
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitEvent
import agency.android.client.organization.state.UnitRead
import agency.android.organization.chart
import agency.android.organization.state.FlowReading
import agency.android.organization.unit
import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Test

/** Which events are a member's, in which teams they are read, and what the list says of what was read. */
class MemberRecentModelTest {
    private val now = Instant.parse("2026-12-08T12:00:00Z")
    private val builder = ChartMember("builder", "Builder", ChartMemberKind.AGENT, null, "dev", "alice", emptyList(), "dev")
    private val alice = ChartMember("alice", "Alice", ChartMemberKind.PERSON, "member", "dev", null, emptyList(), "dev")

    private fun message(id: String, at: String, from: String, to: String) = UnitEvent.Message(id, at, from, to, "")
    private fun item(id: String, at: String, kind: String, assignee: String?, by: String? = null) =
        UnitEvent.Item(id, at, kind, "T-$id", "Title", assignee, null, null, by)
    private fun inTeam(team: String, vararg events: UnitEvent) = events.map { TeamEvent(team, it) }

    private fun team(id: String, parent: String? = null) = unit(id, parent).copy(team = ChartTeam("node"))
    private val tree = chart(units = listOf(unit("product"), team("dev", "product"), team("docs", "product"), team("ops"), unit("solo")))

    // The names: how each team that names the member calls them.

    @Test fun eachTeamThatNamesTheMemberGivesTheNameItCallsThemAndTheNodesJoinIsTheOnlyOne() {
        val readings = mapOf<String, UnitRead<List<AgentState>>>(
            "dev" to UnitRead.Ready(listOf(AgentState("builder", "builder-1", "idle", null, ""))),
            "docs" to UnitRead.Ready(listOf(AgentState("builder", "writer-2", "idle", null, ""), AgentState("other", "builder", "idle", null, ""))),
            "ops" to UnitRead.Ready(listOf(AgentState("other", "builder", "idle", null, ""))),
            "qa" to UnitRead.Failed(Failure.TRANSPORT), "web" to UnitRead.Denied, "api" to UnitRead.Unavailable)
        assertEquals(mapOf("dev" to "builder-1", "docs" to "writer-2"), namesOf(builder, readings))
    }

    @Test fun everyTeamOfTheOrgIsAskedForTheNamesAndTheTeamTheChartGivesTheMemberOnceMore() {
        assertEquals(listOf("dev", "docs", "ops"), nameTeamsOf(tree, builder))
        assertEquals(listOf("dev", "docs", "ops", "gone"), nameTeamsOf(tree, builder.copy(team = "gone")))
        assertEquals(listOf("dev", "docs", "ops"), nameTeamsOf(tree, alice.copy(team = null)))
    }

    @Test fun theNamesAreAwaitedUntilEveryTeamAskedHasAnswered() {
        val answered = UnitRead.Ready(emptyList<AgentState>())
        assertEquals(true, areNamesAwaited(listOf("dev", "docs"), mapOf("dev" to answered)))
        assertEquals(false, areNamesAwaited(listOf("dev", "docs"), mapOf("dev" to answered, "docs" to UnitRead.Denied)))
        assertEquals(false, areNamesAwaited(emptyList(), emptyMap()))
    }

    // The teams the events are read in.

    @Test fun anAgentIsReadInTheTeamsOfItsUnitAndUnderItAndAPersonInThoseOfTheirTeam() {
        val agent = builder.copy(unit = "product", team = "dev")
        assertEquals(listOf("dev", "docs"), recentTeamsOf(tree, agent, emptyList()).map { it.id })
        val person = alice.copy(unit = "dev", team = "product")
        assertEquals(listOf("dev", "docs"), recentTeamsOf(tree, person, emptyList()).map { it.id })
        // The unit the person is in is not the one that is read: their `team` is.
        assertEquals(listOf("dev"), recentTeamsOf(tree, alice.copy(unit = "product", team = "dev"), emptyList()).map { it.id })
    }

    @Test fun theTeamsThatNameTheMemberAreReadToo_OnceEachAndAfterTheOnesOfTheirUnit() {
        val agent = builder.copy(unit = "product")
        assertEquals(listOf("dev", "docs", "ops"), recentTeamsOf(tree, agent, listOf("ops", "dev", "ops")).map { it.id })
        // A person in a unit with no team of its own is read in the teams that name them.
        assertEquals(listOf("docs", "ops"), recentTeamsOf(tree, alice.copy(unit = "solo", team = "solo"), listOf("ops", "docs")).map { it.id })
        assertEquals(emptyList<String>(), recentTeamsOf(tree, alice.copy(unit = "solo", team = "solo"), emptyList()).map { it.id })
    }

    @Test fun aTeamIsToldByTheLabelTheChartGivesItsUnit() {
        val labelled = chart(units = listOf(team("dev").copy(label = "Development"), team("ops").copy(label = "Operations")))
        assertEquals(listOf(RecentTeam("dev", "Development"), RecentTeam("ops", "Operations")), recentTeamsOf(labelled, builder.copy(unit = "dev"), listOf("ops")).let { it.take(2) })
    }

    @Test fun aTeamThatIsNotInTheChartIsToldByItsId() {
        assertEquals(listOf(RecentTeam("gone", "gone")), recentTeamsOf(tree, alice.copy(team = "solo"), listOf("gone")))
    }

    // Which events are theirs.

    @Test fun theEventsOfTheMemberAreTheirMessagesWhatWasAddedForThemAndTheirPullRequestsByTheNameOfTheTeamThatReportedThem() {
        val events = inTeam("dev",
            message("1", "2026-12-08T11:00:00Z", "builder-1", "boss"), message("2", "2026-12-08T11:01:00Z", "boss", "builder-1"),
            message("3", "2026-12-08T11:02:00Z", "boss", "reviewer"), item("4", "2026-12-08T11:03:00Z", "itemAdded", "builder-1"),
            item("5", "2026-12-08T11:04:00Z", "itemAdded", "reviewer"), item("6", "2026-12-08T11:05:00Z", "itemAdded", null),
            item("7", "2026-12-08T11:06:00Z", "prOpened", null, by = "builder-1"), item("8", "2026-12-08T11:07:00Z", "statusChanged", "builder-1"),
            item("9", "2026-12-08T11:08:00Z", "prMerged", null, by = "builder-1"), item("10", "2026-12-08T11:09:00Z", "prOpened", null, by = "reviewer"),
            item("11", "2026-12-08T11:10:00Z", "prMerged", null, by = null), item("12", "2026-12-08T11:11:00Z", "prOpened", "builder-1"))
        assertEquals(listOf("9", "7", "4", "2", "1"), recentOf(events, mapOf("dev" to "builder-1"), emptySet(), now).map { it.event.id })
    }

    @Test fun aNameIsOnlyTheirsInTheTeamThatGivesIt() {
        val events = inTeam("dev", message("1", "2026-12-08T11:00:00Z", "writer-2", "boss")) + inTeam("docs", message("2", "2026-12-08T11:01:00Z", "writer-2", "boss"),
            message("3", "2026-12-08T11:02:00Z", "builder-1", "boss")) + inTeam("ops", message("4", "2026-12-08T11:03:00Z", "builder-1", "boss"))
        assertEquals(listOf("2"), recentOf(events, mapOf("dev" to "builder-1", "docs" to "writer-2"), emptySet(), now).map { it.event.id })
    }

    @Test fun aTeamThatDoesNotNameTheMemberHasNoEventsOfTheirs() {
        assertEquals(emptyList<TeamEvent>(), recentOf(inTeam("dev", message("1", "2026-12-08T11:00:00Z", "a", "b")), emptyMap(), emptySet(), now))
    }

    @Test fun theWindowIsTheLastSixHoursAndAnUnreadableTimeIsNotInIt() {
        val events = inTeam("dev", message("old", "2026-12-08T05:59:59Z", "a", "b"), message("edge", "2026-12-08T06:00:00Z", "a", "b"), message("bad", "yesterday", "a", "b"))
        assertEquals(listOf("edge"), recentOf(events, mapOf("dev" to "a"), emptySet(), now).map { it.event.id })
    }

    @Test fun atMostEightShowNewestFirstWhateverTeamTheyCameFrom() {
        val events = (1..10).flatMap { inTeam(if (it % 2 == 0) "dev" else "docs", message("m$it", "2026-12-08T11:%02d:00Z".format(it), "a", "b")) }
        assertEquals((10 downTo 3).map { "m$it" }, recentOf(events, mapOf("dev" to "a", "docs" to "a"), emptySet(), now).map { it.event.id })
    }

    @Test fun theMovesOfTheTasksTheyHoldComeWithTheirRefsWhicheverTeamReportsThemAndNoOtherMove() {
        val events = inTeam("dev", item("1", "2026-12-08T11:00:00Z", "statusChanged", null), item("2", "2026-12-08T11:01:00Z", "statusChanged", "builder-1")) +
            inTeam("ops", item("3", "2026-12-08T11:02:00Z", "statusChanged", null), item("4", "2026-12-08T11:03:00Z", "itemAdded", "builder-1"))
        assertEquals(listOf("3", "1"), recentOf(events, mapOf("dev" to "builder-1"), setOf("T-1", "T-3"), now).map { it.event.id })
    }

    // What the list says.

    private val ready = UnitRead.Ready(ActivityPage("2026-12-08T12:00:00Z", emptyList(), false, "2026-12-08T12:00:00Z"))
    private val dev = RecentTeam("dev", "Development")
    private val docs = RecentTeam("docs", "Docs")
    private val mine = listOf(message("1", "2026-12-08T11:00:00Z", "builder-1", "boss"))
    private val names = mapOf("dev" to "builder-1")
    private fun flow(answer: UnitRead<ActivityPage>?, events: List<UnitEvent> = emptyList()) = FlowReading(answer, events)
    private fun section(teams: List<RecentTeam>, flows: Map<String, FlowReading>, names: Map<String, String> = this.names, areNamesAwaited: Boolean = false, held: HeldRefs = HeldRefs(emptySet(), false)) =
        recentSectionOf(teams, names, flows, areNamesAwaited, held, now)

    @Test fun anEmptyListWaitsWhileTheTicketsThatSayWhichMovesAreTheirsAreAskedButAListWithRowsDoesNot() {
        val asked = HeldRefs(emptySet(), isAwaited = true)
        assertEquals(RecentSection.Awaiting, section(listOf(dev), mapOf("dev" to flow(ready)), held = asked))
        assertEquals(RecentSection.Known(emptyList(), emptyList(), true), section(listOf(dev), mapOf("dev" to flow(ready))))
        assertEquals(RecentSection.Known(listOf(RecentRow(null, mine.single())), emptyList(), false), section(listOf(dev), mapOf("dev" to flow(ready, mine)), held = asked))
    }

    @Test fun withNoTeamToReadTheListSaysThereIsNone() {
        assertEquals(RecentSection.NoTeam, section(emptyList(), emptyMap()))
    }

    @Test fun theirEventsAreListedWhateverTheStateOfTheReadsAndTheTeamIsToldOnlyWhereSeveralAreRead() {
        assertEquals(RecentSection.Known(listOf(RecentRow(null, mine.single())), emptyList(), false), section(listOf(dev), mapOf("dev" to flow(ready, mine))))
        assertEquals(RecentSection.Known(listOf(RecentRow("Development", mine.single())), listOf("Docs"), false),
            section(listOf(dev, docs), mapOf("dev" to flow(ready, mine), "docs" to flow(UnitRead.Failed(Failure.TRANSPORT)))))
    }

    @Test fun anEmptyListIsABarWhileATeamOrTheNamesAreStillRead() {
        assertEquals(RecentSection.Awaiting, section(listOf(dev), mapOf("dev" to flow(null))))
        assertEquals(RecentSection.Awaiting, section(listOf(dev), emptyMap()))
        assertEquals(RecentSection.Awaiting, section(listOf(dev, docs), mapOf("dev" to flow(ready), "docs" to flow(null))))
        assertEquals(RecentSection.Awaiting, section(listOf(dev), mapOf("dev" to flow(ready)), areNamesAwaited = true))
        // A list that has rows is shown as it is.
        assertEquals(RecentSection.Known(listOf(RecentRow("Development", mine.single())), emptyList(), false),
            section(listOf(dev, docs), mapOf("dev" to flow(ready, mine), "docs" to flow(null)), areNamesAwaited = true))
    }

    @Test fun nothingMovedIsSaidOnlyWhenEveryTeamWasReadAndReportsActivity() {
        assertEquals(RecentSection.Known(emptyList(), emptyList(), true), section(listOf(dev, docs), mapOf("dev" to flow(ready), "docs" to flow(ready))))
    }

    @Test fun aFailedOrRefusedReadIsUnreadAndANodeThatReportsNoActivityIsSilent() {
        assertEquals(RecentSection.Known(emptyList(), listOf("Development"), false), section(listOf(dev), mapOf("dev" to flow(UnitRead.Failed(Failure.TRANSPORT)))))
        assertEquals(RecentSection.Known(emptyList(), listOf("Development"), false), section(listOf(dev), mapOf("dev" to flow(UnitRead.Denied))))
        assertEquals(RecentSection.Known(emptyList(), emptyList(), false), section(listOf(dev), mapOf("dev" to flow(UnitRead.Unavailable))))
        assertEquals(RecentSection.Known(emptyList(), listOf("Docs"), false), section(listOf(dev, docs), mapOf("dev" to flow(UnitRead.Unavailable), "docs" to flow(UnitRead.Denied))))
        assertEquals(RecentSection.Known(emptyList(), emptyList(), false), section(listOf(dev, docs), mapOf("dev" to flow(ready), "docs" to flow(UnitRead.Unavailable))))
    }
}
