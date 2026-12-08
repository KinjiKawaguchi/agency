package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.plugins.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

class AdmittedUnitPluginSpecsTest {
    @Test fun aReplacedDelegateStopsTheOldReadAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.pluginSpecs!!
        f.active.restore(f.node())
        assertEquals(SpecsRead.Failed(Failure.NOT_ADMITTED), old.read())
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitPage!!.pluginSpecs!!.read() is SpecsRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun aDisconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().unitPage!!.pluginSpecs!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(SpecsRead.Failed(Failure.NOT_ADMITTED), reader.read())
        }
    }

    @Test fun onlyAnAdmissionFailureExpiresTheCredentialAndADeniedIsNeitherAFailureNorTheEnd() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.result = SpecsRead.Failed(reason)
            assertEquals(SpecsRead.Failed(reason), f.active.organizations().unitPage!!.pluginSpecs!!.read())
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
        val denied = Fixture(); denied.result = SpecsRead.Denied
        assertEquals(SpecsRead.Denied, denied.active.organizations().unitPage!!.pluginSpecs!!.read())
        assertFalse(denied.active.needsSignIn())
    }

    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        var during: () -> Unit = {}
        var result: SpecsRead? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val specs = UnitPluginSpecs { calls++; during(); result ?: SpecsRead.Ready(emptyList()) }
                override val unitPage = UnitPageReads(NoUnitStates, pluginSpecs = specs)
            }
        }
    }
}
