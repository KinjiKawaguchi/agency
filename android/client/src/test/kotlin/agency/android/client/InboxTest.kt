package agency.android.client

import agency.android.client.inbox.*
import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class InboxTest {
    @Test fun sharedSnapshotsUseTheNodesViewerLists() {
        val local = fixtureClient().inbox()
        assertEquals(listOf("r-1", "r-2"), local.requests.map { it.key.request })
        assertEquals(1, local.waitingPeople)
        assertEquals(listOf(InboxGroup.QUESTIONS), local.requests.map { it.group }.distinct())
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
        assertEquals(InboxGroup.DECISIONS, inbox.requests.last().group)
        assertFalse(inbox.requests.last().request.isKnownKind)
    }

    @Test fun unknownFieldsAreIgnoredButMismatchedTeamAndDuplicateIdsAreRejected() {
        val extended = fixture("team-snapshot-local").replaceFirst("{", "{\"future\":{\"anything\":1},")
        assertEquals(2, fixtureClient(snapshot = extended).inbox().requests.size)
        val future = fixtureClient(snapshot = extended.replace("\"question\"", "\"future\"")).inbox()
        assertEquals(2, future.requests.size)
        assertTrue(future.requests.all { !it.request.isKnownKind && it.group == InboxGroup.DECISIONS })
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
}
