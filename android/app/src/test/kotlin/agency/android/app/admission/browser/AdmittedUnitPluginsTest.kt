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

class AdmittedUnitPluginsTest {
    @Test fun delegateReplacementUnderSameLeaseStopsOldPluginsAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.plugins!!
        f.active.restore(f.node())
        assertEquals(PluginsRead.Failed(Failure.NOT_ADMITTED), old.read("acme", "app", "ja"))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitPage!!.plugins!!.read("acme", "app", "ja") is PluginsRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }
    @Test fun disconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().unitPage!!.plugins!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(PluginsRead.Failed(Failure.NOT_ADMITTED), reader.read("acme", "app", "ja"))
            if (!disconnect) assertFalse(f.active.needsSignIn())
        }
    }
    @Test fun onlyAnAdmissionFailureExpiresTheCredential() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.reason = reason
            assertEquals(PluginsRead.Failed(reason), f.active.organizations().unitPage!!.plugins!!.read("acme", "app", "ja"))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
    }
    @Test fun aNodeWithNoPluginsAnswersDeniedAndThatIsNeitherAFailureNorTheEndOfTheSignIn() {
        val f = Fixture(); f.denied = true
        assertEquals(PluginsRead.Denied, f.active.organizations().unitPage!!.plugins!!.read("acme", "app", "ja"))
        assertFalse(f.active.needsSignIn())
        assertEquals(1, f.calls)
    }
    @Test fun theReadReachesItsSourceWithTheOrgTheUnitAndTheLanguageItWasAskedFor() {
        val f = Fixture()
        val reader = f.active.organizations().unitPage!!.plugins!!
        reader.read("acme", "site", "en")
        reader.read("globex", "app", "ja")
        assertEquals(listOf("acme/site/en", "globex/app/ja"), f.asked)
    }
    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        val asked = mutableListOf<String>()
        var during: () -> Unit = {}
        var reason: Failure? = null
        var denied = false
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val plugins = UnitPlugins { org, unit, lang ->
                    calls++; asked += "$org/$unit/$lang"; during()
                    if (denied) PluginsRead.Denied else reason?.let { PluginsRead.Failed(it) } ?: PluginsRead.Ready(UnitPanels(org, unit, emptyList()))
                }
                override val unitPage = UnitPageReads(NoUnitStates, plugins = plugins)
            }
        }
    }
}
