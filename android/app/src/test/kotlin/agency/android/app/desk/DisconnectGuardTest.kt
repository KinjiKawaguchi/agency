package agency.android.app.desk

import agency.android.client.reading.Reading

import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DisconnectGuardTest {
    @Test fun zeroLeavesWithoutAConfirmationButKeptAndUnreadableNeedConsent() = runTest {
        for (ids in listOf(emptySet(), setOf("a"), setOf("a", "b"), null)) {
            var leaves = 0
            val guard = DisconnectGuard(backgroundScope, { it(DisconnectSnapshot(ids)) }, { leaves++ })
            guard.request(); runCurrent()
            assertEquals(if (ids == emptySet<String>()) 1 else 0, leaves)
            if (ids != emptySet<String>()) {
                assertEquals(ids?.size, (guard.state.value as Reading.Complete).value.count)
                guard.confirm(); runCurrent()
                assertEquals(1, leaves)
            }
        }
    }

    @Test fun newIdentitiesAndUnreadableChangesMustBeShownAgainEvenAtTheSameCount() = runTest {
        var ids: Set<String>? = setOf("a")
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { it(DisconnectSnapshot(ids)) }, { leaves++ })
        guard.request(); runCurrent()
        ids = setOf("b")
        guard.confirm(); runCurrent()
        assertEquals(0, leaves)
        assertEquals(setOf("b"), (guard.state.value as Reading.Complete).value.ids)
        ids = null
        guard.confirm(); runCurrent()
        assertEquals(0, leaves)
        assertNull((guard.state.value as Reading.Complete).value.count)
        guard.confirm(); runCurrent()
        assertEquals(1, leaves)
    }

    @Test fun cancelAndRepeatedClicksCannotLeaveOrKeepALateConfirmation() = runTest {
        val ready = CompletableDeferred<Unit>()
        var reads = 0
        var leaves = 0
        val guard = DisconnectGuard(backgroundScope, { reads++; ready.await(); it(DisconnectSnapshot(setOf("a"))) }, { leaves++ })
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
        val guard = DisconnectGuard(backgroundScope, { it(DisconnectSnapshot(ids)) }, { destination = it })
        guard.request("http://127.0.0.1:4701"); runCurrent()
        ids = emptySet()
        guard.confirm(); runCurrent()
        assertEquals("http://127.0.0.1:4701", destination)
    }
}
