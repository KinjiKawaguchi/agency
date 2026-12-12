package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.pairing.DeviceChangeOutcome
import agency.android.client.pairing.DeviceChangeResult
import org.junit.Assert.*
import org.junit.Test

/**
 * A signed device change is the admitted delegate's alone, sent once, and one whose admission changed while it was out is not known, never failed or done. The delegate is a fake: nothing
 * here reaches a node or an org, and the change is a demo document.
 */
class AdmittedDeviceChangeTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")
    private val taken = DeviceChangeResult.Taken(DeviceChangeOutcome.APPLIED, null)

    private fun install(send: (String) -> DeviceChangeResult = { taken }) = active.install(ChangesNode(send), credential)

    @Test fun aChangeIsSentToTheDelegateOnceAsItIsAndItsAnswerIsPassedOn() {
        val asked = mutableListOf<String>()
        install { asked += it; taken }
        assertEquals(taken, active.sendDeviceChange("""{"a":1}"""))
        assertEquals(listOf("""{"a":1}"""), asked)
    }

    @Test fun aNodeThatCannotTakeAChangeIsOneTheAppCannotUseForThis() {
        active.install(FakeNode(), credential)
        assertEquals(DeviceChangeResult.Failed(Failure.UPDATE_NODE), active.sendDeviceChange("{}"))
        assertFalse(active.needsSignIn())
    }

    @Test fun aChangeOfADisconnectedLeaseIsAFailureAndNothingIsSent() {
        var asked = 0
        install { asked++; taken }
        lifecycle.forget(address)
        assertEquals(DeviceChangeResult.Failed(Failure.NOT_ADMITTED), active.sendDeviceChange("{}"))
        assertEquals(0, asked)
    }

    @Test fun aDisconnectDuringAChangeIsNotKnown() {
        install { lifecycle.forget(address); taken }
        assertEquals(DeviceChangeResult.NotKnown, active.sendDeviceChange("{}"))
    }

    @Test fun aDelegateReplacedDuringAChangeIsNotKnownAndKeepsTheAdmission() {
        active.restore(ChangesNode { active.restore(ChangesNode { taken }); taken })
        assertEquals(DeviceChangeResult.NotKnown, active.sendDeviceChange("{}"))
        assertFalse(active.needsSignIn())
    }

    @Test fun aSignInEndedByTheNodeEndsTheAdmissionAndIsAFailure() {
        install { DeviceChangeResult.Failed(Failure.NOT_ADMITTED) }
        assertEquals(DeviceChangeResult.Failed(Failure.NOT_ADMITTED), active.sendDeviceChange("{}"))
        assertTrue(active.needsSignIn())
    }

    @Test fun everyOtherResultIsPassedOnAsItIsAndKeepsTheAdmission() {
        var sent = 0
        for (result in listOf(DeviceChangeResult.NotKnown, DeviceChangeResult.Refused(409, "no"), DeviceChangeResult.Failed(Failure.TRANSPORT), DeviceChangeResult.Taken(DeviceChangeOutcome.PENDING, "wait"))) {
            install { sent++; result }
            assertEquals(result, active.sendDeviceChange("{}"))
            assertFalse(active.needsSignIn())
        }
        assertEquals("one send for each, none again", 4, sent)
    }

    @Test fun aFailureTheDelegateThrowsBeforeItWasSentIsAFailureAndKeepsTheAdmission() {
        active.install(ThrowingNode(), credential)
        assertEquals(DeviceChangeResult.Failed(Failure.INVALID_RESPONSE), active.sendDeviceChange("{}"))
        assertFalse(active.needsSignIn())
    }
}

private class ChangesNode(private val send: (String) -> DeviceChangeResult) : HomeNode by FakeNode(), DeviceChangesHomeNode {
    override fun sendDeviceChange(signedChange: String): DeviceChangeResult = send(signedChange)
}

private class ThrowingNode : HomeNode by FakeNode(), DeviceChangesHomeNode {
    override fun sendDeviceChange(signedChange: String): DeviceChangeResult = throw NodeFailure(Failure.INVALID_RESPONSE)
}
