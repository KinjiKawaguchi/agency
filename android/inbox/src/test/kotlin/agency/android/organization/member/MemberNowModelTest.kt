package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitRead
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** What an agent's team says of them, and which of its events are theirs. */
class MemberNowModelTest {
    private val builder = ChartMember("builder", "Builder", ChartMemberKind.AGENT, null, "dev", "alice", emptyList(), "dev")
    private val state = AgentState("builder", "builder-1", "working", "2026-12-08T11:00:00Z", "Reviewing")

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
}
