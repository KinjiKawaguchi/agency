package agency.android.app.desk

import agency.android.client.reading.Reading
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DisconnectGuardTest {
    @Test fun aCheckIsWholeOnlyWhenEveryPartWasReadAndNamesEachPartItCouldNotRead() {
        val read: Set<String>? = setOf("a")
        for (mask in 0 until 8) {
            val snapshot = DisconnectSnapshot(read.takeIf { mask and 1 == 0 }, read.takeIf { mask and 2 == 0 }, read.takeIf { mask and 4 == 0 })
            val unread = listOfNotNull(DisconnectPart.DECISIONS.takeIf { mask and 1 != 0 },
                DisconnectPart.MESSAGES.takeIf { mask and 2 != 0 }, DisconnectPart.DRAFTS.takeIf { mask and 4 != 0 })
            val reading = disconnectReading(snapshot)
            if (unread.isEmpty()) assertEquals(Reading.Complete(snapshot), reading)
            else assertEquals(unread, (reading as Reading.Partial).missing.map { it.part })
            assertEquals(snapshot, reading.snapshot)
        }
        assertNull(Reading.Loading.let { it as DisconnectRead }.snapshot)
    }

    @Test fun zeroLeavesWithoutAConfirmationButKeptAndUnreadableNeedConsent() = runTest {
        for (ids in listOf(emptySet(), setOf("a"), setOf("a", "b"), null)) {
            var leaves = 0
            val guard = DisconnectGuard(backgroundScope, { it(DisconnectSnapshot(ids, emptySet(), emptySet())) }, { leaves++ })
            guard.request(); runCurrent()
            assertEquals(if (ids == emptySet<String>()) 1 else 0, leaves)
            if (ids != emptySet<String>()) {
                assertEquals(ids?.size, guard.state.value!!.snapshot!!.count)
                guard.confirm(); runCurrent()
                assertEquals(1, leaves)
            }
        }
    }

    @Test fun newIdentitiesAndUnreadableChangesMustBeShownAgainEvenAtTheSameCount() = runTest {
        var ids: Set<String>? = setOf("a")
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { it(DisconnectSnapshot(ids, emptySet(), emptySet())) }, { leaves++ })
        guard.request(); runCurrent()
        ids = setOf("b")
        guard.confirm(); runCurrent()
        assertEquals(0, leaves)
        assertEquals(setOf("b"), guard.state.value!!.snapshot!!.ids)
        ids = null
        guard.confirm(); runCurrent()
        assertEquals(0, leaves)
        assertNull(guard.state.value!!.snapshot!!.count)
        guard.confirm(); runCurrent()
        assertEquals(1, leaves)
    }

    @Test fun cancelAndRepeatedClicksCannotLeaveOrKeepALateConfirmation() = runTest {
        val ready = CompletableDeferred<Unit>()
        var reads = 0
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { reads++; ready.await(); it(DisconnectSnapshot(setOf("a"), emptySet(), emptySet())) }, { leaves++ })
        guard.request(); guard.request(); guard.confirm(); runCurrent()
        assertEquals(1, reads)
        guard.cancel(); ready.complete(Unit); runCurrent()
        assertNull(guard.state.value); assertEquals(0, leaves)
        guard.request(); runCurrent(); guard.cancel(); guard.confirm(); runCurrent()
        assertNull(guard.state.value); assertEquals(0, leaves)
    }

    @Test fun completedDecisionsCanLeaveAtRecheckAndTheRequestedDestinationIsPreserved() = runTest {
        var ids = setOf("a")
        var destination: String? = null
        val guard = DisconnectGuard(backgroundScope, { it(DisconnectSnapshot(ids, emptySet(), emptySet())) }, { destination = it })
        guard.request("http://127.0.0.1:4701"); runCurrent()
        ids = emptySet()
        guard.confirm(); runCurrent()
        assertEquals("http://127.0.0.1:4701", destination)
    }
    @Test fun oneInspectionCannotLeaveTwiceOrReplaceItsCompletedPrompt() = runTest {
        var callback: ((DisconnectSnapshot) -> Unit)? = null
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { callback = it }, { leaves++ })
        guard.request(); runCurrent()
        val kept = DisconnectSnapshot(emptySet(), setOf("message"), emptySet())
        callback!!(kept)
        callback!!(DisconnectSnapshot(emptySet(), emptySet(), emptySet()))
        assertEquals(0, leaves)
        assertEquals(kept, guard.state.value!!.snapshot!!)
        guard.confirm(); runCurrent()
        callback!!(kept); callback!!(kept)
        assertEquals(1, leaves)
    }

    @Test fun aRevisionChangeAloneNeedsFreshConsent() = runTest {
        var fresh = DisconnectSnapshot(setOf("decision"), setOf("message"), setOf("draft"), "before")
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { it(fresh) }, { leaves++ })
        guard.request(); runCurrent()
        fresh = fresh.copy(revision = "after")
        guard.confirm(); runCurrent()
        assertEquals(0, leaves)
        assertEquals(fresh, guard.state.value!!.snapshot!!)
        guard.confirm(); runCurrent()
        assertEquals(1, leaves)
    }

}
