package agency.android.client.pairing

import org.junit.Assert.*
import org.junit.Test

/** How the undelivered decisions divide by the device being removed: demo ids only. */
class QueuedDecisionsTest {
    private val device = listOf(OrgRemoval("acme", "d-laptop", "d-phone", false), OrgRemoval("other", "d-laptop-2", "d-phone-2", false))
    private fun entry(org: String = "acme", signer: String? = "d-laptop", queued: Boolean = true) = LoggedDecision(org, signer, queued)
    private fun count(vararg entries: LoggedDecision, full: Boolean = false) = queuedCount(DecisionLog(entries.toList(), full), device)

    @Test fun onlyTheDecisionsTheNodeStillHoldsAreCounted() {
        assertEquals(QueuedCount(1, 0, 0, false), count(entry(), entry(queued = false), entry(signer = null, queued = false), entry(signer = "d-other", queued = false)))
        assertEquals(QueuedCount(0, 0, 0, false), count())
    }

    @Test fun aDecisionCountsForTheDeviceOnlyInTheOrgItWasMadeInAndUnderTheIdTheDeviceHasThere() {
        val counted = count(entry("acme", "d-laptop"), entry("other", "d-laptop-2"), entry("acme", "d-laptop-2"), entry("other", "d-laptop"), entry("third", "d-laptop"))
        assertEquals(2, counted.signedByDevice)
        assertEquals("the other three are another device's", 3, counted.byOthers)
        assertEquals(0, counted.notRecorded)
    }

    @Test fun aDecisionWithNoSignerIsNotRecordedAndIsNeitherTheDevicesNorAnotherOnes() {
        val counted = count(entry(), entry(signer = null), entry(org = "third", signer = null), entry(signer = "d-other"))
        assertEquals(QueuedCount(signedByDevice = 1, notRecorded = 2, byOthers = 1, isAtLeast = false), counted)
        assertEquals(4, counted.total)
    }

    @Test fun aFullLogMakesEveryCountAFloor() {
        assertTrue(count(entry(), full = true).isAtLeast)
        assertFalse(count(entry(), full = false).isAtLeast)
    }

    @Test fun aDeviceNoOrgListsOwnsNoDecision() {
        assertEquals(QueuedCount(0, 1, 1, false), queuedCount(DecisionLog(listOf(entry(), entry(signer = null)), false), emptyList()))
    }
}
