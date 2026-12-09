package agency.android.settings.devices

import agency.android.client.node.Failure
import agency.android.client.pairing.*
import org.junit.Assert.*
import org.junit.Test

/** The steps of removing one device from the orgs this app can sign in. Demo ids only; nothing here signs or sends anything. */
class RemovalRunTest {
    private val acme = OrgRemoval("acme", "d-laptop-1", "d-phone-1", isLast = false)
    private val other = OrgRemoval("other", "d-laptop-2", "d-phone-2", isLast = false)
    private val third = OrgRemoval("third", "d-laptop-3", "d-phone-3", isLast = false)
    private fun runOf(vararg orgs: OrgRemoval): RemovalRun = RemovalRun.of(removalPlanOf(
        DeviceList(orgs.map { OrgDevices(it.org, listOf(Device(requireNotNull(it.signerId), "key-phone", "Phone"), Device(it.deviceId, "key-laptop", "Laptop"))) }, emptyList()),
        devicePublicKey = "key-laptop", ownPublicKey = "key-phone"))
    private val run = runOf(acme, other, third)
    private fun taken(outcome: DeviceChangeOutcome = DeviceChangeOutcome.APPLIED, message: String? = null) = DeviceChangeResult.Taken(outcome, message)

    @Test fun theOrgsAreTriedInTheOrderTheNodeListsThemOneAfterTheOneBeforeWasTaken() {
        assertEquals(acme, run.next)
        val first = run.sent(taken())
        assertEquals(other, first.next)
        val second = first.sent(taken(DeviceChangeOutcome.PENDING, "held for the owner"))
        assertEquals(third, second.next)
        val last = second.sent(taken(DeviceChangeOutcome.QUEUED, "queued"))
        assertNull(last.next)
        assertTrue(last.isOver)
        assertEquals(
            listOf(RemovalStep.Taken("acme", DeviceChangeOutcome.APPLIED, null), RemovalStep.Taken("other", DeviceChangeOutcome.PENDING, "held for the owner"),
                RemovalStep.Taken("third", DeviceChangeOutcome.QUEUED, "queued")), last.steps)
        assertTrue(last.needsListRead)
    }

    @Test fun aRunIsNotOverBeforeItsLastOrgIsDone() {
        assertFalse(run.isOver)
        assertFalse(run.sent(taken()).isOver)
        assertFalse(run.steps.isNotEmpty())
        assertFalse("nothing was sent yet, so there is nothing to read again", run.needsListRead)
    }

    @Test fun aChangeTheNodeRefusedStopsTheRunAndTheOrgsAfterItAreNotTried() {
        val refused = run.sent(taken()).sent(DeviceChangeResult.Refused(409, "not allowed"))
        assertEquals(RemovalStep.Refused("other", 409, "not allowed"), refused.steps.last())
        assertNull(refused.next)
        assertTrue(refused.isOver)
        assertTrue("the first org was written", refused.needsListRead)
    }

    @Test fun aChangeThatWasNotSentStopsTheRunAndSaysWhy() {
        val failed = run.sent(DeviceChangeResult.Failed(Failure.NOT_ADMITTED))
        assertEquals(listOf(RemovalStep.Failed("acme", Failure.NOT_ADMITTED)), failed.steps)
        assertNull(failed.next)
    }

    @Test fun aChangeWhoseAnswerDidNotComeStopsTheRunNeverGoesOnAndIsNeverSentAgainAndTheListIsReadAgain() {
        val unknown = run.sent(DeviceChangeResult.NotKnown)
        assertEquals(listOf(RemovalStep.NotKnown("acme")), unknown.steps)
        assertNull("the next org is not tried: what happened to this one is not known", unknown.next)
        assertTrue(unknown.needsListRead)
        assertThrows(IllegalArgumentException::class.java) { unknown.sent(taken()) }
        assertThrows(IllegalArgumentException::class.java) { unknown.notSigned() }
        assertEquals("the org is not put back in the queue", 1, unknown.steps.size)
    }

    @Test fun aPromptTheOwnerCancelledSendsNothingAndNeedsNoReadWhereNothingWasSentBefore() {
        val cancelled = run.notSigned()
        assertEquals(listOf(RemovalStep.NotSigned("acme")), cancelled.steps)
        assertNull(cancelled.next)
        assertFalse(cancelled.needsListRead)
        val later = run.sent(taken()).notSigned()
        assertEquals(RemovalStep.NotSigned("other"), later.steps.last())
        assertNull(later.next)
        assertTrue("the first org was written", later.needsListRead)
    }

    @Test fun aRunWithNoOrgHasNothingToSend() {
        val empty = runOf()
        assertNull(empty.next)
        assertTrue(empty.isOver)
        assertThrows(IllegalArgumentException::class.java) { empty.sent(taken()) }
        assertThrows(IllegalArgumentException::class.java) { empty.notSigned() }
    }

    @Test fun aRunIsMadeOnlyOfAPlanThatMayBeCarriedOutAndOnlyOfTheOrgsThisAppSignsIn() {
        fun plan(vararg orgs: OrgDevices, device: String = "key-laptop") = removalPlanOf(DeviceList(orgs.toList(), emptyList()), device, "key-phone")
        fun devices(org: String, vararg ids: Pair<String, String>) = OrgDevices(org, ids.map { (id, key) -> Device(id, key, "L") })
        val ok = plan(devices("acme", "d-phone" to "key-phone", "d-l" to "key-laptop"), devices("other", "d-t" to "key-tablet", "d-l2" to "key-laptop"))
        assertEquals(listOf("acme"), generateSequence(RemovalRun.of(ok)) { if (it.next == null) null else it.sent(taken()) }.take(5).last().steps.map { it.org })
        assertNull("the last device of an org is not removed", RemovalRun.of(plan(devices("solo", "d-l" to "key-laptop"), devices("acme", "d-phone" to "key-phone", "d-l" to "key-laptop"))).next)
        assertNull("a device this app cannot sign for is not removed", RemovalRun.of(plan(devices("acme", "d-t" to "key-tablet", "d-l" to "key-laptop"))).next)
        assertNull(RemovalRun.of(plan(devices("acme", "d-phone" to "key-phone"), device = "key-gone")).next)
    }
}
