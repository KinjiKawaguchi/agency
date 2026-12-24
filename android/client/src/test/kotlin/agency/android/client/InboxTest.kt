package agency.android.client

import agency.android.client.inbox.*
import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class InboxTest {
    @Test fun theLogsRefusalsOfTheViewersTeamsAreReadAndNothingElse() {
        fun entry(id: String, org: String, team: String, state: String, title: String? = "Ship it?") =
            """{"id":"$id","org":"$org","team":"$team","kind":"answer","target":"r-1",${title?.let { "\"title\":\"$it\"," } ?: ""}"text":"","decidedAt":"2026-11-24T12:00:00Z","state":$state}"""
        val refused = """{"kind":"refused","message":"not a member"}"""
        val log = """{"entries":[${listOf(
            entry("a1", "acme", "app", refused),
            entry("a2", "acme", "app", refused, title = null),
            entry("a3", "acme", "app", """{"kind":"applied"}"""),
            entry("a4", "acme", "app", """{"kind":"queued","attempts":2,"nextAt":"2026-11-24T12:05:00Z","lastError":"down"}"""),
            entry("a5", "acme", "app", """{"kind":"delivered"}"""),
            entry("a6", "other", "app", refused),
            entry("a7", "acme", "site", refused),
            entry("a8", "acme", "app", """{"kind":"refused"}"""),
            entry("a9", "acme", "app", """{"kind":"withdrawn","message":"a state this app does not know"}"""),
        ).joinToString(",")}]}"""
        val read = fixtureClient(decisions = log).inbox().refusedLater
        assertEquals(listOf("a1", "a2"), read.map { it.id })
        assertEquals(RefusedLater("a1", RequestKey("acme", "app", "r-1"), "Acme", "app", "Ship it?", "2026-11-24T12:00:00Z", "not a member"), read[0])
        // A decision the log keeps no title for is named by what it answered, as the web names it.
        assertEquals("r-1", read[1].title)
        assertTrue(fixtureClient().inbox().refusedLater.isEmpty())
        expectFailure(Failure.INVALID_RESPONSE) { fixtureClient(decisions = "{}").inbox() }
    }

    @Test fun sharedSnapshotsUseTheNodesViewerLists() {
        val local = fixtureClient().inbox()
        assertEquals(listOf("r-1", "r-2"), local.requests.map { it.key.request })
        assertEquals(1, local.waitingPeople)
        assertEquals(listOf(InboxGroup.REQUESTS), local.requests.map { it.group }.distinct())
        val replica = fixtureClient(snapshot = fixture("team-snapshot-replica")).inbox()
        assertTrue(replica.requests.isEmpty())
        assertEquals(1, replica.waitingPeople)
    }

    @Test fun missingNodeArraysAndIncompleteReadsNeverBecomeEmptySuccess() {
        for (key in listOf("mine", "waitingOnViewer")) {
            val json = wireJson.parseToJsonElement(fixture("team-snapshot-local")).jsonObject
            expectFailure(Failure.INVALID_RESPONSE) { fixtureClient(snapshot = JsonObject(json - key).toString()).inbox() }
        }
        val inbox = fixtureClient().inbox()
        expectFailure(Failure.INVALID_RESPONSE) { InboxSnapshot(inbox.me, emptyList()) }
        expectFailure(Failure.INVALID_RESPONSE) { InboxSnapshot(inbox.me, inbox.teams + inbox.teams) }
        expectFailure(Failure.INVALID_RESPONSE) { fixtureClient(snapshot = "{}").inbox() }
    }

    @Test fun ownerTurnsAndUnknownWordsAreReadWithoutInventingPermission() {
        val local = fixtureClient().inbox()
        val team = local.teams.single()
        val request = team.view.requests.first()
        val requests = listOf(
            request.copy(id = "owner", waiting = "owner", kind = "proposal"),
            request.copy(id = "team", waiting = "team"),
            request.copy(id = "future", waiting = "future"),
            request.copy(id = "unknown-kind", kind = "future"),
            request.copy(id = "not-mine"),
        )
        val changed = team.copy(view = team.view.copy(requests = requests), mine = requests.dropLast(1).map { it.id })
        val inbox = InboxSnapshot(local.me, listOf(changed))
        assertEquals(listOf("owner", "unknown-kind"), inbox.requests.map { it.key.request })
        assertEquals(listOf(InboxGroup.REQUESTS), inbox.requests.map { it.group }.distinct())
        assertFalse(inbox.requests.last().request.isKnownKind)
    }

    @Test fun unknownFieldsAreIgnoredButMismatchedTeamAndDuplicateIdsAreRejected() {
        val extended = fixture("team-snapshot-local").replaceFirst("{", "{\"future\":{\"anything\":1},")
        assertEquals(2, fixtureClient(snapshot = extended).inbox().requests.size)
        val future = fixtureClient(snapshot = extended.replace("\"question\"", "\"future\"")).inbox()
        assertEquals(2, future.requests.size)
        assertTrue(future.requests.all { !it.request.isKnownKind && it.group == InboxGroup.REQUESTS })
        val wrongTeam = extended.replace("\"team\": \"app\"", "\"team\": \"other\"")
        expectFailure(Failure.INVALID_RESPONSE) { fixtureClient(snapshot = wrongTeam).inbox() }
        val local = fixtureClient().inbox()
        val team = local.teams.single()
        val repeated = team.copy(view = team.view.copy(requests = team.view.requests + team.view.requests.first()))
        expectFailure(Failure.INVALID_RESPONSE) { InboxSnapshot(local.me, listOf(repeated)) }
        assertNotEquals(RequestKey("a", "b", "r"), RequestKey("a", "c", "r"))
        assertNotEquals(RequestKey("a", "b", "r"), RequestKey("c", "b", "r"))
    }

    @Test fun anyGuestFieldPresenceRemovesOwnerOnlyChanges() {
        val original = fixture("me-root-changes")
        assertEquals(3, fixtureClient(me = original).inbox().me.rootChanges.size)
        for (value in listOf("null", "false", "{}", "\"future\"")) {
            val guest = original.replaceFirst("{", "{\"guest\":$value,")
            val me = fixtureClient(me = guest).inbox().me
            assertTrue(me.isGuest)
            assertTrue(me.rootChanges.isEmpty())
        }
    }

    @Test fun whatTheLogHoldsAsQueuedKeepsItsRequestOffTheList() {
        fun entry(target: String, state: String, kind: String = "answer", team: String = "app") =
            """{"id":"e-$target-$kind","org":"acme","team":"$team","kind":"$kind","target":"$target","text":"","decidedAt":"2026-11-24T12:00:00Z","state":{"kind":"$state"}}"""
        fun listed(vararg entries: String) =
            fixtureClient(decisions = """{"entries":[${entries.joinToString(",")}]}""").inbox().requests.map { it.key.request }
        assertEquals(listOf("r-2"), listed(entry("r-1", "queued")))
        for (state in listOf("applied", "delivered", "refused")) assertEquals(listOf("r-1", "r-2"), listed(entry("r-1", state)))
        assertEquals("another kind answers another thing", listOf("r-1", "r-2"), listed(entry("r-1", "queued", kind = "judge")))
        assertEquals("another team's", listOf("r-1", "r-2"), listed(entry("r-1", "queued", team = "site")))
    }

    @Test fun theLogIsReadBeforeTheTeamsSoThatWhatATeamTakesInBetweenIsStillHeldAsQueued() {
        val asked = mutableListOf<String>()
        fixtureClient(asked = asked::add).inbox()
        assertTrue(asked.indexOf("/api/decisions?limit=20") in 0 until asked.indexOf("/api/orgs/acme/teams/app/view"))
    }

    @Test fun aQueuedCommentKeepsNoRequestOffTheList() {
        val local = fixtureClient().inbox()
        val team = local.teams.single()
        val options = listOf(RequestOption("go", "Release", true))
        val requests = team.view.requests.map { if (it.id == "r-1") it.copy(options = options) else it }
        val withOptions = team.copy(view = team.view.copy(requests = requests))
        fun queued(target: String, choice: String? = null) = QueuedSend("acme", "app", "answer", target, choice)
        fun listed(vararg sends: QueuedSend) = InboxSnapshot(local.me, listOf(withOptions), queued = sends.toList()).requests.map { it.key.request }
        assertEquals(listOf("r-1", "r-2"), listed(queued("r-1")))
        assertEquals(listOf("r-2"), listed(queued("r-1", "go")))
        assertEquals("words are the answer of a request with no options", listOf("r-1"), listed(queued("r-2")))
    }
}
