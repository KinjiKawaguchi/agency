package agency.android.client.organization.state

import agency.android.client.fixture
import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** One read of a team's view serves every page that asks for it within a short time, and each page takes only its own part of it. */
class TeamViewTest {
    private val snapshot = fixture("team-snapshot-local")
    private val path = "/api/orgs/acme/teams/app/view"

    private class Fixture(var body: String, var status: Int = 200) {
        val paths = mutableListOf<String>()
        val clock = SteppingClock()
        val client = UnitStateClient(emptySet(),
            Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App"), Team("site", "Site")))), emptyList(), false), clock) {
            paths += it; NodeResponse(status, body)
        }
    }

    @Test fun theAgentsThePeopleAndTheWaitingRequestsOfATeamAreOneRequestToTheNode() {
        val f = Fixture(snapshot)
        assertTrue(f.client.agents("acme", "app") is UnitRead.Ready)
        assertTrue(f.client.people("acme", "app", "alice") is UnitRead.Ready)
        assertEquals(UnitRead.Ready(2), f.client.waiting("acme", "app"))
        assertEquals(listOf(path), f.paths)
    }

    @Test fun aReadAfterTheTimeItIsKeptIsANewRequestAndOneJustBeforeIsNot() {
        val f = Fixture(snapshot)
        f.client.waiting("acme", "app")
        f.clock.advance(SHARED_VIEW_MILLIS - 1)
        f.client.agents("acme", "app")
        assertEquals(1, f.paths.size)
        f.clock.advance(1)
        f.client.agents("acme", "app")
        assertEquals(2, f.paths.size)
    }

    @Test fun eachTeamIsReadOnItsOwn() {
        val f = Fixture(snapshot)
        f.client.waiting("acme", "app")
        f.body = snapshot.replace("\"team\": \"app\"", "\"team\": \"site\"")
        f.client.waiting("acme", "site")
        assertEquals(listOf(path, "/api/orgs/acme/teams/site/view"), f.paths)
    }

    @Test fun aNewAnswerIsTakenOnceTheOldOneIsNoLongerKept() {
        val f = Fixture(snapshot)
        assertEquals(UnitRead.Ready(2), f.client.waiting("acme", "app"))
        f.body = snapshot.replace(Regex("\"mine\": \\[[^\\]]*\\]"), "\"mine\": [\"r-1\"]")
        assertEquals(UnitRead.Ready(2), f.client.waiting("acme", "app"))
        f.clock.pastSharedView()
        assertEquals(UnitRead.Ready(1), f.client.waiting("acme", "app"))
    }

    @Test fun aFailedReadIsNotKeptSoTheNextOneAsksTheNodeAgain() {
        val f = Fixture(snapshot, status = 500)
        assertEquals(UnitRead.Failed(Failure.REJECTED), f.client.waiting("acme", "app"))
        f.status = 200
        assertEquals(UnitRead.Ready(2), f.client.waiting("acme", "app"))
        assertEquals(2, f.paths.size)
    }

    @Test fun aPartThatIsWrongDoesNotTakeAwayAnotherPartOfTheSameAnswer() {
        val f = Fixture(snapshot.replace(Regex("\"mine\": \\[[^\\]]*\\]"), "\"mine\": [\"r-1\", \"r-1\"]"))
        assertEquals(UnitRead.Failed(Failure.INVALID_RESPONSE), f.client.waiting("acme", "app"))
        assertTrue(f.client.agents("acme", "app") is UnitRead.Ready)
        assertEquals(1, f.paths.size)
    }

    @Test fun aViewThatIsNotReadyGivesEveryPartTheSameAnswer() {
        for (answer in listOf(UnitRead.Denied, UnitRead.Unavailable, UnitRead.Failed(Failure.TRANSPORT))) {
            val states = object : UnitStates {
                override fun view(org: String, team: String): UnitRead<TeamView> = answer
                override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Unavailable
            }
            assertEquals(answer, states.agents("acme", "app"))
            assertEquals(answer, states.people("acme", "app", "alice"))
            assertEquals(answer, states.waiting("acme", "app"))
        }
    }

    @Test fun aReadyViewGivesEachPartItsOwnAnswer() {
        val states = object : UnitStates {
            override fun view(org: String, team: String): UnitRead<TeamView> = UnitRead.Ready(TeamView(
                agentsRead = { UnitRead.Ready(listOf(AgentState("a", "a-rt", "idle", null, ""))) },
                waitingRead = { UnitRead.Ready(4) },
                peopleRead = { viewer -> UnitRead.Failed(if (viewer == "alice") Failure.REJECTED else Failure.TRANSPORT) },
            ))
            override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Unavailable
        }
        assertEquals(UnitRead.Ready(listOf(AgentState("a", "a-rt", "idle", null, ""))), states.agents("acme", "app"))
        assertEquals(UnitRead.Ready(4), states.waiting("acme", "app"))
        assertEquals(UnitRead.Failed(Failure.REJECTED), states.people("acme", "app", "alice"))
        assertEquals(UnitRead.Failed(Failure.TRANSPORT), states.people("acme", "app", null))
    }

    @Test fun aRefusedViewIsNotReadAgainByAnotherPart() {
        val f = Fixture(snapshot, status = 403)
        assertEquals(UnitRead.Denied, f.client.waiting("acme", "app"))
        assertEquals(UnitRead.Denied, f.client.agents("acme", "app"))
        assertEquals(UnitRead.Denied, f.client.people("acme", "app", "alice"))
        assertEquals(1, f.paths.size)
    }
}
