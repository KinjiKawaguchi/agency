package agency.android.client.organization.state

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2267: no failed or refused read is a successful empty unit. */
class UnitStateClientTest {
    @Test fun joinsOnlyTheNodesAgentIdsAndKeepsUnknownApartFromIdle() {
        val f = Fixture()
        val states = (f.client.agents("acme", "app") as UnitRead.Ready).value
        assertEquals(listOf(AgentState("agent-a", "runtime-a", "working", null, "Reviewing")), states)
        f.body = view.replace("working", "future-state")
        assertEquals("unknown", (f.client.agents("acme", "app") as UnitRead.Ready).value.single().state)
        f.body = view.replace(",\"agentParties\":[{\"name\":\"runtime-a\",\"id\":\"agent-a\"}]", "")
        assertEquals(emptyList<AgentState>(), (f.client.agents("acme", "app") as UnitRead.Ready).value)
    }
    @Test fun guestUnlistedTeamAndInvalidPathNeverReachTransport() {
        val guest = Fixture(guest = true)
        assertEquals(UnitRead.Denied, guest.client.agents("acme", "app"))
        val f = Fixture()
        assertEquals(UnitRead.Denied, f.client.agents("elsewhere", "app"))
        assertEquals(UnitRead.Denied, f.client.activity("acme", "missing", since))
        assertEquals(UnitRead.Failed(Failure.INVALID_INPUT), f.client.agents("acme", "../app"))
        assertTrue(f.paths.isEmpty()); assertTrue(guest.paths.isEmpty())
    }
    @Test fun refusalStopsOnlyThisTeamsThisResourceUntilANewSession() {
        val f = Fixture(firstStatus = 403)
        repeat(2) { assertEquals(UnitRead.Denied, f.client.agents("acme", "app")) }
        assertEquals(1, f.paths.size)
        f.status = 200; f.body = page
        assertTrue(f.client.activity("acme", "app", since) is UnitRead.Ready)
        f.body = view.replace("\"team\":\"app\"", "\"team\":\"site\"")
        assertTrue(f.client.agents("acme", "site") is UnitRead.Ready)
    }
    @Test fun unsupportedActivityAndFailureAreNotAnEmptySuccess() {
        for (status in listOf(302, 401, 404, 429, 500, 503)) {
            val f = Fixture(firstStatus = status, firstBody = "private node text")
            val answer = f.client.activity("acme", "app", since)
            val expected = when (status) {
                302, 401 -> UnitRead.Failed(Failure.NOT_ADMITTED)
                404 -> UnitRead.Unavailable
                else -> UnitRead.Failed(Failure.REJECTED)
            }
            assertEquals(expected, answer); assertFalse(answer.toString().contains("private"))
        }
        val f = Fixture(capable = false)
        assertEquals(UnitRead.Unavailable, f.client.activity("acme", "app", since))
        assertTrue(f.paths.isEmpty())
    }
    @Test fun checksScopeAndMalformedFieldsWithoutLosingFutureEventKinds() {
        val f = Fixture(firstBody = page)
        val result = (f.client.activity("acme", "app", since) as UnitRead.Ready).value
        assertEquals(1, result.events.size); assertEquals("event-1", result.events.single().id)
        assertFalse(result.truncated)
        for (bad in listOf(page.replace("\"acme\"", "\"other\""),
            page.replace("\"app\"", "\"site\""), page.replace("false", "\"false\""),
            page.replace("\"events\":[", "\"events\":null,\"ignored\":["),
            page.replace("\"id\":\"event-1\"", "\"id\":\"../invalid\""), "{}", "null")) {
            f.body = bad
            assertEquals(bad, UnitRead.Failed(Failure.INVALID_RESPONSE), f.client.activity("acme", "app", since))
        }
    }
    @Test fun validatesSinceBeforeItBecomesAQueryAndRetriesTransientFailures() {
        val f = Fixture(firstBody = page)
        for (bad in listOf("x&limit=1", "2026-12-04T10:00:00+00:00", "2026-12-04t10:00:00z")) {
            assertEquals(UnitRead.Failed(Failure.INVALID_INPUT), f.client.activity("acme", "app", bad))
        }
        assertTrue(f.paths.isEmpty())
        f.status = 503
        assertEquals(UnitRead.Failed(Failure.REJECTED), f.client.activity("acme", "app", since))
        f.status = 200
        assertTrue(f.client.activity("acme", "app", since) is UnitRead.Ready)
        assertEquals(2, f.paths.size)
        assertTrue(f.paths.all { it == "/api/orgs/acme/teams/app/activity?since=2026-12-04T10%3A00%3A00Z" })
    }
    @Test fun duplicateJoinsAndMalformedPeopleAreNotInventedStates() {
        val f = Fixture()
        for (body in listOf(view.replace("\"state\":\"working\"", "\"state\":null"),
            view.replace("\"people\":[", "\"people\":null,\"ignored\":["),
            view.replace("{\"name\":\"runtime-a\",\"id\":\"agent-a\"}",
                "{\"name\":\"runtime-a\",\"id\":\"agent-a\"},{\"name\":\"runtime-a\",\"id\":\"agent-b\"}"))) {
            f.body = body
            assertEquals(UnitRead.Failed(Failure.INVALID_RESPONSE), f.client.agents("acme", "app"))
        }
    }
    @Test fun aReadEmptyPageIsEmptyAndAnUnknownLastEventStillMovesTheCursor() {
        val f = Fixture(firstBody = page)
        assertEquals("2026-12-04T10:02:00Z", (f.client.activity("acme", "app", since) as UnitRead.Ready).value.through)
        f.body = """{"org":"acme","team":"app","generatedAt":"2026-12-04T11:00:00Z","events":[],"truncated":false}"""
        val empty = (f.client.activity("acme", "app", since) as UnitRead.Ready).value
        assertEquals(emptyList<UnitEvent>(), empty.events)
        assertEquals("2026-12-04T11:00:00Z", empty.through)
    }
    @Test fun checksWireTimeOrderingAndDuplicatesBeforeDrawingAnything() {
        val f = Fixture()
        for (bad in listOf(page.replace("event-2", "event-1"),
            page.replace("10:02:00Z", "10:00:30Z"), page.replace("10:01:00Z", "10:00:00Z"),
            page.replace("10:01:00Z", "10:01:00+00:00"), page.replace("10:01:00Z", "10:01:00z"),
            page.replace("2026-12-04T10:01:00Z", "2026-02-30T10:01:00Z"))) {
            f.body = bad
            assertEquals(UnitRead.Failed(Failure.INVALID_RESPONSE), f.client.activity("acme", "app", since))
        }
    }
    private class Fixture(firstStatus: Int = 200, firstBody: String = view, capable: Boolean = true, guest: Boolean = false) {
        val paths = mutableListOf<String>()
        val clock = SteppingClock()
        /** What the node answers: a new answer is read at once, so a change of it moves the clock past the time a read of a view is kept. */
        var body: String = firstBody
            set(value) { field = value; clock.pastSharedView() }
        var status: Int = firstStatus
            set(value) { field = value; clock.pastSharedView() }
        val client = UnitStateClient(if (capable) setOf("activity") else emptySet(),
            Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", listOf(Team("app", "App"), Team("site", "Site")))), emptyList(), guest), clock) {
            paths += it; NodeResponse(status, body)
        }
    }
    companion object {
        const val since = "2026-12-04T10:00:00Z"
        const val view = """{"view":{"org":"acme","team":"app","people":[{"id":"runtime-a","label":"Not an id","state":"working","status":"Reviewing"},{"id":"unmapped","label":"agent-b","state":"idle","status":""}]},"agentParties":[{"name":"runtime-a","id":"agent-a"}]}"""
        const val page = """{"org":"acme","team":"app","generatedAt":"2026-12-04T11:00:00Z","events":[{"id":"event-1","at":"2026-12-04T10:01:00Z","kind":"message","from":"runtime-a","to":"runtime-b","summary":"Review"},{"id":"event-2","at":"2026-12-04T10:02:00Z","kind":"futureKind"}],"truncated":false}"""
    }
}
