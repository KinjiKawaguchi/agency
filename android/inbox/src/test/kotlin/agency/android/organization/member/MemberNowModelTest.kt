package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitEvent
import agency.android.client.organization.state.UnitRead
import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** What an agent's team says of them, and which of its events are theirs. */
class MemberNowModelTest {
    private val now = Instant.parse("2026-12-08T12:00:00Z")
    private val builder = ChartMember("builder", "Builder", ChartMemberKind.AGENT, null, "dev", "alice", emptyList(), "dev")
    private val state = AgentState("builder", "builder-1", "working", "2026-12-08T11:00:00Z", "Reviewing")

    private fun message(id: String, at: String, from: String, to: String) = UnitEvent.Message(id, at, from, to, "")
    private fun item(id: String, at: String, kind: String, assignee: String?) =
        UnitEvent.Item(id, at, kind, "T-$id", "Title", assignee, null, null)

    @Test fun theTeamsAnswerIsTheMembersReadingAndOnlyTheNodesJoinNamesThem() {
        val other = AgentState("reviewer", "builder", "idle", null, "")
        assertEquals(NowReading.Known(state), nowReadingOf(builder, mapOf("dev" to UnitRead.Ready(listOf(other, state)))))
        // A participant that is called like the agent is not the agent: only the node's join counts.
        assertEquals(NowReading.NotReported, nowReadingOf(builder, mapOf("dev" to UnitRead.Ready(listOf(other)))))
    }

    @Test fun noAnswerYetIsNotAnAnswerOfNoState() {
        assertEquals(NowReading.Awaiting, nowReadingOf(builder, emptyMap()))
        assertEquals(NowReading.Awaiting, nowReadingOf(builder, mapOf("other" to UnitRead.Ready(listOf(state)))))
    }

    @Test fun aFailedReadIsTheTeamFailedAndARefusalIsNotReported() {
        assertEquals(NowReading.TeamFailed, nowReadingOf(builder, mapOf("dev" to UnitRead.Failed(Failure.TRANSPORT))))
        assertEquals(NowReading.NotReported, nowReadingOf(builder, mapOf("dev" to UnitRead.Denied)))
        assertEquals(NowReading.NotReported, nowReadingOf(builder, mapOf("dev" to UnitRead.Unavailable)))
    }

    @Test fun anAgentInNoTeamHasNoReadingToWaitFor() {
        assertEquals(NowReading.NotReported, nowReadingOf(builder.copy(team = null), emptyMap()))
    }

    @Test fun onlyAStateTheTeamKnowsIsTheHeadState() {
        assertEquals(state, headStateOf(NowReading.Known(state)))
        assertNull(headStateOf(NowReading.Known(state.copy(state = "unknown"))))
        assertNull(headStateOf(NowReading.Known(state.copy(state = "a future state"))))
        for (reading in listOf(NowReading.Awaiting, NowReading.TeamFailed, NowReading.NotReported)) assertNull(headStateOf(reading))
    }

    @Test fun theEventsOfTheMemberAreTheirMessagesAndWhatWasAddedForThemByTheTeamsName() {
        val events = listOf(
            message("1", "2026-12-08T11:00:00Z", "builder-1", "boss"), message("2", "2026-12-08T11:01:00Z", "boss", "builder-1"),
            message("3", "2026-12-08T11:02:00Z", "boss", "reviewer"), item("4", "2026-12-08T11:03:00Z", "itemAdded", "builder-1"),
            item("5", "2026-12-08T11:04:00Z", "itemAdded", "reviewer"), item("6", "2026-12-08T11:05:00Z", "itemAdded", null),
            item("7", "2026-12-08T11:06:00Z", "prOpened", "builder-1"), item("8", "2026-12-08T11:07:00Z", "statusChanged", "builder-1"))
        assertEquals(listOf("4", "2", "1"), recentOf(events, "builder-1", now).map { it.id })
    }

    @Test fun aMemberWhoseTeamGivesNoNameHasNoEvents() {
        assertEquals(emptyList<UnitEvent>(), recentOf(listOf(message("1", "2026-12-08T11:00:00Z", "a", "b")), null, now))
    }

    @Test fun theWindowIsTheLastSixHoursAndAnUnreadableTimeIsNotInIt() {
        val events = listOf(message("old", "2026-12-08T05:59:59Z", "a", "b"), message("edge", "2026-12-08T06:00:00Z", "a", "b"),
            message("bad", "yesterday", "a", "b"))
        assertEquals(listOf("edge"), recentOf(events, "a", now).map { it.id })
    }

    @Test fun atMostEightShowNewestFirst() {
        val events = (1..10).map { message("m$it", "2026-12-08T11:%02d:00Z".format(it), "a", "b") }
        assertEquals((10 downTo 3).map { "m$it" }, recentOf(events, "a", now).map { it.id })
    }
}
