package agency.android.client

import agency.android.client.inbox.*
import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class SnapshotSourceTest {
    private val replica = wireJson.parseToJsonElement(fixture("team-snapshot-replica")).jsonObject
    private val source = replica.getValue("source").jsonObject

    @Test fun sharedSnapshotsKeepTheSourceAndReadTimes() {
        assertEquals(SnapshotSourceKind.LOCAL, fixtureClient().inbox().teams.single().source.knownKind)
        val snapshot = fixtureClient(snapshot = replica.toString()).inbox().teams.single()
        assertEquals(SnapshotSourceKind.REPLICA, snapshot.source.knownKind)
        assertEquals("replica", snapshot.source.kind)
        assertEquals("2026-11-24T12:00:00Z", snapshot.source.fetchedAt)
        assertEquals("2026-11-24T12:00:00Z", snapshot.source.triedAt)
        assertNull(snapshot.source.error)
    }

    @Test fun failedReplicaRefreshRemainsDistinguishableFromSuccessfulRead() {
        val fresh = fixtureClient(snapshot = replica.toString()).inbox()
        val failedSource = JsonObject(source + mapOf(
            "triedAt" to JsonPrimitive("2026-11-24T12:01:00Z"), "error" to JsonPrimitive("unavailable"),
        ))
        val stale = fixtureClient(snapshot = JsonObject(replica + ("source" to failedSource)).toString()).inbox()
        assertNotEquals(fresh, stale)
        assertEquals(fresh.teams.single().view, stale.teams.single().view)
        assertEquals(fresh.waitingPeople, stale.waitingPeople)
        assertEquals(fresh.requests, stale.requests)
        assertEquals(SnapshotSourceKind.REPLICA, stale.teams.single().source.knownKind)
        assertEquals("2026-11-24T12:00:00Z", stale.teams.single().source.fetchedAt)
        assertEquals("2026-11-24T12:01:00Z", stale.teams.single().source.triedAt)
        assertEquals("unavailable", stale.teams.single().source.error)
    }

    @Test fun unknownSourcesGiveNoAssuranceOfFreshness() {
        val unknown = JsonObject(source + ("kind" to JsonPrimitive("future")))
        val snapshot = fixtureClient(snapshot = JsonObject(replica + ("source" to unknown)).toString()).inbox()
        assertEquals("future", snapshot.teams.single().source.kind)
        assertEquals(SnapshotSourceKind.UNKNOWN, snapshot.teams.single().source.knownKind)
        assertEquals("2026-11-24T12:00:00Z", snapshot.teams.single().source.fetchedAt)
        val minimal = JsonObject(mapOf("kind" to JsonPrimitive("future")))
        val view = fixtureClient(snapshot = JsonObject(replica + ("source" to minimal)).toString()).inbox()
        assertEquals(SnapshotSourceKind.UNKNOWN, view.teams.single().source.knownKind)
        assertNull(view.teams.single().source.fetchedAt)
    }

    @Test fun missingSourceOrReplicaAttemptTimeIsNotACompleteSnapshot() {
        expectFailure(Failure.INVALID_RESPONSE) { fixtureClient(snapshot = JsonObject(replica - "source").toString()).inbox() }
        for (invalid in listOf(JsonNull, JsonObject(source - "kind"), JsonObject(source - "triedAt"))) {
            expectFailure(Failure.INVALID_RESPONSE) {
                fixtureClient(snapshot = JsonObject(replica + ("source" to invalid)).toString()).inbox()
            }
        }
        val withoutFetchTime = JsonObject(source - "fetchedAt")
        val kept = fixtureClient(snapshot = JsonObject(replica + ("source" to withoutFetchTime)).toString()).inbox()
        assertEquals(SnapshotSourceKind.REPLICA, kept.teams.single().source.knownKind)
        assertNull(kept.teams.single().source.fetchedAt)
    }
}
