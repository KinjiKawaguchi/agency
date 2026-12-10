package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.recovery.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

class AdmittedRecoveryKeysTest {
    private val keys = listOf(OrgRecoveryKey("acme", "Acme", RecoveryKeyState.NOT_MADE))

    @Test fun anAdapterThatCannotReadTheKeysGivesNoReader() {
        assertNull(Fixture(serves = false).active.organizations().recoveryKeys)
    }

    @Test fun theReaderIsNotHandedOutAfterTheAdmissionEndedOrChanged() {
        val ended = Fixture()
        val orgs = ended.active.organizations()
        ended.lifecycle.forget(ended.address)
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { orgs.recoveryKeys }.reason)
        val replaced = Fixture()
        val before = replaced.active.organizations()
        replaced.active.restore(replaced.node())
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { before.recoveryKeys }.reason)
        assertFalse("a replaced delegate is not the sign-in's end", replaced.active.needsSignIn())
    }

    @Test fun aReplacedDelegateStopsTheOldReadAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().recoveryKeys!!
        f.active.restore(f.node())
        assertEquals(RecoveryKeysRead.Failed(Failure.NOT_ADMITTED), old.read())
        assertEquals(0, f.calls)
        assertEquals(RecoveryKeysRead.Ready(keys), f.active.organizations().recoveryKeys!!.read())
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun aDisconnectOrReplacementDuringTheReadCannotPublishItsAnswer() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().recoveryKeys!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(RecoveryKeysRead.Failed(Failure.NOT_ADMITTED), reader.read())
        }
    }

    @Test fun onlyAnAdmissionFailureExpiresTheCredentialAndADeniedIsNeitherAFailureNorTheEnd() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.result = RecoveryKeysRead.Failed(reason)
            assertEquals(RecoveryKeysRead.Failed(reason), f.active.organizations().recoveryKeys!!.read())
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
        val denied = Fixture(); denied.result = RecoveryKeysRead.Denied
        assertEquals(RecoveryKeysRead.Denied, denied.active.organizations().recoveryKeys!!.read())
        assertFalse(denied.active.needsSignIn())
    }

    private inner class Fixture(private val serves: Boolean = true) {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        var during: () -> Unit = {}
        var result: RecoveryKeysRead? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme", true))
                override fun chart(org: String) = ChartRead.Unsupported
                override val recoveryKeys: RecoveryKeysSource? = if (serves) object : RecoveryKeysSource {
                    override fun read(): RecoveryKeysRead { calls++; during(); return result ?: RecoveryKeysRead.Ready(keys) }
                } else null
            }
        }
    }
}
