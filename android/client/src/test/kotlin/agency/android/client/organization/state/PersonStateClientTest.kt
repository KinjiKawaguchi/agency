package agency.android.client.organization.state

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The people a team's view names: a participant is a person only through the node's join, by exact name, and the viewer is the one exception. */
class PersonStateClientTest {
    private val ann = AgentState("ann", "ann-rt", "working", "2026-12-08T11:00:00Z", "Writing")
    private val bob = AgentState("bob", "bob-rt", "idle", null, "")

    @Test fun aParticipantIsAPersonOnlyThroughTheNodesJoinAndNeverByItsName() {
        val f = Fixture(body(parties = """[{"name":"ann-rt","id":"ann"}]"""))
        assertEquals(listOf(ann), ready(f.client.people("acme", "app", "alice")))
        // A participant called like a person of the org (here `bob`) is not that person: only an entry of the join names one.
        f.body = body(people = withParticipant("bob", "Not them"), parties = """[{"name":"ann-rt","id":"ann"}]""")
        assertEquals(listOf(ann), ready(f.client.people("acme", "app", "alice")))
    }

    @Test fun theAgentsOfTheTeamAreNotPeopleAndTheOtherWayAround() {
        val f = Fixture(body(parties = """[{"name":"ann-rt","id":"ann"}]""", agents = """[{"name":"bob-rt","id":"builder"}]"""))
        assertEquals(listOf(ann), ready(f.client.people("acme", "app", "alice")))
        assertEquals(listOf(AgentState("builder", "bob-rt", "idle", null, "")), ready(f.client.agents("acme", "app")))
        f.body = body(agents = """[{"name":"bob-rt","id":"builder"}]""")
        assertEquals(emptyList<AgentState>(), ready(f.client.people("acme", "app", "alice")))
    }

    @Test fun anAbsentJoinIsNoPeopleAndNotAFailedRead() {
        assertEquals(emptyList<AgentState>(), ready(Fixture(body()).client.people("acme", "app", "alice")))
        assertEquals(emptyList<AgentState>(), ready(Fixture(body(parties = "[]")).client.people("acme", "app", "alice")))
    }

    @Test fun theViewersOwnParticipantIsTheViewerWhenTheAnswerSaysWhoTheViewerIs() {
        val f = Fixture(body(parties = """[{"name":"bob-rt","id":"bob"}]""", viewer = "ann-rt"))
        assertEquals(listOf(bob, ann.copy(id = "alice")), ready(f.client.people("acme", "app", "alice")))
    }

    @Test fun theViewerExceptionNeverAppliesWhereTheJoinOrTheAnswerSaysOtherwise() {
        val parties = """[{"name":"bob-rt","id":"bob"}]"""
        val cases = mapOf(
            "an entry names that participant" to body(parties = """[{"name":"ann-rt","id":"zed"}]""", viewer = "ann-rt"),
            "another participant names the viewer's person" to body(parties = """[{"name":"bob-rt","id":"alice"}]""", viewer = "ann-rt"),
            "the answer has no viewer" to body(parties = parties),
            "the viewer is empty" to body(parties = parties, viewer = ""),
            "the viewer is empty and a participant has an empty name" to body(people = withParticipant("", "No name"), parties = parties, viewer = ""),
            "the viewer is no participant of the team" to body(parties = parties, viewer = "nobody-rt"),
            "the viewer differs by case" to body(parties = parties, viewer = "ANN-RT"),
            "the viewer differs by a space" to body(parties = parties, viewer = "ann-rt "))
        for ((why, text) in cases) {
            val people = ready(Fixture(text).client.people("acme", "app", "alice"))
            // The only way to be `alice` is a join entry that names a participant so (`bob-rt` in the second case), never the viewer exception.
            assertTrue(why, people.none { it.id == "alice" && it.name != "bob-rt" })
        }
        // Not asked on behalf of anyone: there is no viewer person to give the participant to.
        assertTrue(ready(Fixture(body(parties = parties, viewer = "ann-rt")).client.people("acme", "app", null)).none { it.id == "alice" || it.name == "ann-rt" })
    }

    @Test fun aNameIsComparedExactlyAndAnEntryNamingNoParticipantFailsTheRead() {
        for (name in listOf("ANN-RT", "ann-rt ", " ann-rt")) {
            val f = Fixture(body(parties = """[{"name":"$name","id":"ann"}]"""))
            assertEquals(name, UnitRead.Failed(Failure.INVALID_RESPONSE), f.client.people("acme", "app", "alice"))
        }
    }

    @Test fun aRepeatedKeyOfAnEntryTakesTheLastValueAsTheWebDoes() {
        val f = Fixture(body(parties = """[{"name":"bob-rt","name":"ann-rt","id":"ann"}]"""))
        assertEquals(listOf(ann), ready(f.client.people("acme", "app", "alice")))
    }

    @Test fun duplicateJoinsAndParticipantsAreNotInventedStates() {
        val bad = listOf(
            body(parties = """[{"name":"ann-rt","id":"ann"},{"name":"ann-rt","id":"bob"}]"""),
            body(parties = """[{"name":"ann-rt","id":"ann"},{"name":"bob-rt","id":"ann"}]"""),
            body(people = withParticipant("ann-rt", ""), parties = """[{"name":"ann-rt","id":"ann"}]"""))
        val f = Fixture(bad[0])
        for (text in bad) {
            f.body = text
            assertEquals(UnitRead.Failed(Failure.INVALID_RESPONSE), f.client.people("acme", "app", "alice"))
        }
    }

    @Test fun anIdThatIsNotAPathPartIsNotTakenAsAPerson() {
        val read = Fixture(body(parties = """[{"name":"ann-rt","id":"../ann"}]""")).client.people("acme", "app", "alice")
        assertTrue(read.toString(), read is UnitRead.Failed)
    }

    @Test fun anAnswerForAnotherOrgOrTeamIsNotTaken() {
        val parties = """[{"name":"ann-rt","id":"ann"}]"""
        for (text in listOf(body(parties = parties, org = "other"), body(parties = parties, team = "site"))) {
            assertEquals(UnitRead.Failed(Failure.INVALID_RESPONSE), Fixture(text).client.people("acme", "app", "alice"))
        }
    }

    @Test fun anUnknownStateStaysApartFromIdle() {
        val f = Fixture(body(parties = """[{"name":"ann-rt","id":"ann"}]""").replace("\"working\"", "\"a-future-state\""))
        assertEquals("unknown", ready(f.client.people("acme", "app", "alice")).single().state)
    }

    @Test fun theViewResourceIsReadAndItsRefusalIsSharedWithTheAgentsRead() {
        val f = Fixture(body(parties = """[{"name":"ann-rt","id":"ann"}]"""), firstStatus = 403)
        assertEquals(UnitRead.Denied, f.client.agents("acme", "app"))
        assertEquals(UnitRead.Denied, f.client.people("acme", "app", "alice"))
        assertEquals(listOf("/api/orgs/acme/teams/app/view"), f.paths)
    }

    @Test fun aGuestAnUnlistedTeamAndAnInvalidPathNeverReachTheTransport() {
        val guest = Fixture(body(), guest = true)
        assertEquals(UnitRead.Denied, guest.client.people("acme", "app", "alice"))
        val f = Fixture(body())
        assertEquals(UnitRead.Denied, f.client.people("elsewhere", "app", "alice"))
        assertEquals(UnitRead.Denied, f.client.people("acme", "missing", "alice"))
        assertEquals(UnitRead.Failed(Failure.INVALID_INPUT), f.client.people("acme", "../app", "alice"))
        assertTrue(f.paths.isEmpty() && guest.paths.isEmpty())
    }

    @Test fun aFailureIsNotAnEmptyListAndASignInEndIsOne() {
        for ((status, expected) in listOf(302 to Failure.NOT_ADMITTED, 401 to Failure.NOT_ADMITTED, 429 to Failure.REJECTED, 500 to Failure.REJECTED)) {
            assertEquals(UnitRead.Failed(expected), Fixture("private node text", firstStatus = status).client.people("acme", "app", "alice"))
        }
    }

    /** The people of the team's view, and one participant more, with the given name. */
    private fun withParticipant(name: String, status: String) =
        people.removeSuffix("]") + """,{"id":"$name","state":"working","status":"$status"}]"""

    private fun ready(read: UnitRead<List<AgentState>>) = (read as UnitRead.Ready).value

    private val people = """[{"id":"ann-rt","state":"working","since":"2026-12-08T11:00:00Z","status":"Writing"},{"id":"bob-rt","state":"idle","status":""}]"""

    private fun body(people: String = this.people, parties: String? = null, viewer: String? = null, agents: String? = null,
        org: String = "acme", team: String = "app"): String = buildString {
        append("""{"view":{"org":"$org","team":"$team","people":$people}""")
        if (parties != null) append(""","personParties":$parties""")
        if (agents != null) append(""","agentParties":$agents""")
        if (viewer != null) append(""","viewer":"$viewer"""")
        append("}")
    }

    private class Fixture(firstBody: String, firstStatus: Int = 200, guest: Boolean = false) {
        val paths = mutableListOf<String>()
        val clock = SteppingClock()
        /** What the node answers: a new answer is read at once, so a change of it moves the clock past the time a read of a view is kept. */
        var body: String = firstBody
            set(value) { field = value; clock.pastSharedView() }
        var status: Int = firstStatus
            set(value) { field = value; clock.pastSharedView() }
        val client = UnitStateClient(emptySet(),
            Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App"), Team("site", "Site")))), emptyList(), guest), clock) {
            paths += it; NodeResponse(status, body)
        }
    }
}
