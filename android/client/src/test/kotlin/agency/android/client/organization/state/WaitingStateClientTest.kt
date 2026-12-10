package agency.android.client.organization.state

import agency.android.client.fixture
import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** How many requests of a team wait for the viewer: the node's `mine` whose turn is the viewer's, the set the inbox lists. */
class WaitingStateClientTest {
    /** The team's view with two requests, r-1 and r-2, both the viewer's. */
    private val snapshot = fixture("team-snapshot-local")

    private fun withMine(mine: String) = snapshot.replace(Regex("\"mine\": \\[[^\\]]*\\]"), "\"mine\": $mine")
    private fun withTurnOf(request: String, waiting: String) = snapshot.replace("\"title\": \"$request\"", "\"title\": \"$request\", \"waiting\": \"$waiting\"")

    @Test fun theRequestsTheNodeListsAsTheViewersAreCounted() {
        assertEquals(2, count(Fixture(snapshot)))
        assertEquals(1, count(Fixture(withMine("[\"r-1\"]"))))
        assertEquals(0, count(Fixture(withMine("[]"))))
    }

    @Test fun aRequestWaitingForSomeoneElseIsNotCounted() {
        assertEquals(1, count(Fixture(withTurnOf("Ship it?", "reviewer"))))
        assertEquals(2, count(Fixture(withTurnOf("Ship it?", "owner"))))
    }

    @Test fun aRequestTheNodeDoesNotListAsTheViewersIsNotCountedWhateverItsTurn() {
        assertEquals(0, count(Fixture(withMine("[]").replace("\"title\": \"Ship it?\"", "\"title\": \"Ship it?\", \"waiting\": \"owner\""))))
    }

    @Test fun anAnswerThatDoesNotHangTogetherIsNotCounted() {
        val bad = listOf(
            withMine("[\"r-1\", \"r-9\"]"),
            withMine("[\"r-1\", \"r-1\"]"),
            snapshot.replace("\"id\": \"r-2\"", "\"id\": \"r-1\""),
            withMine("[\"r-1\"]").replace("\"id\": \"r-2\"", "\"id\": \"r-1\""),
            snapshot.replace("\"team\": \"app\",\n    \"work\"", "\"team\": \"site\",\n    \"work\""),
            snapshot.replace("\"org\": \"acme\"", "\"org\": \"elsewhere\""),
            "{}", "[]", "private node text")
        for (text in bad) assertEquals(text, UnitRead.Failed(Failure.INVALID_RESPONSE), Fixture(text).client.waiting("acme", "app"))
    }

    @Test fun aRequestNamedTwiceIsNotCountedTwiceWhateverTheListOfTheViewersSays() {
        // Only r-1 is listed as the viewer's, and the view holds it twice: the one thing wrong with the answer is the repeated id.
        val twice = withMine("[\"r-1\"]").replace("\"id\": \"r-2\"", "\"id\": \"r-1\"")
        assertEquals(UnitRead.Failed(Failure.INVALID_RESPONSE), Fixture(twice).client.waiting("acme", "app"))
    }

    @Test fun theViewResourceIsReadAndItsRefusalIsSharedWithTheAgentsRead() {
        val f = Fixture(snapshot, firstStatus = 403)
        assertEquals(UnitRead.Denied, f.client.waiting("acme", "app"))
        assertEquals(UnitRead.Denied, f.client.agents("acme", "app"))
        assertEquals(listOf("/api/orgs/acme/teams/app/view"), f.paths)
    }

    @Test fun aGuestAnUnlistedTeamAndAnInvalidPathNeverReachTheTransport() {
        val guest = Fixture(snapshot, guest = true)
        assertEquals(UnitRead.Denied, guest.client.waiting("acme", "app"))
        val f = Fixture(snapshot)
        assertEquals(UnitRead.Denied, f.client.waiting("elsewhere", "app"))
        assertEquals(UnitRead.Denied, f.client.waiting("acme", "missing"))
        assertEquals(UnitRead.Failed(Failure.INVALID_INPUT), f.client.waiting("acme", "../app"))
        assertTrue(f.paths.isEmpty() && guest.paths.isEmpty())
    }

    @Test fun aFailureIsNotZeroAndASignInEndIsOne() {
        for ((status, expected) in listOf(302 to Failure.NOT_ADMITTED, 401 to Failure.NOT_ADMITTED, 429 to Failure.REJECTED, 500 to Failure.REJECTED)) {
            assertEquals(UnitRead.Failed(expected), Fixture("private node text", firstStatus = status).client.waiting("acme", "app"))
        }
    }

    private fun count(f: Fixture) = (f.client.waiting("acme", "app") as UnitRead.Ready).value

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
