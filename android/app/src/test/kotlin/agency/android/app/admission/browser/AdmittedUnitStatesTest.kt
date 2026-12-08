package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.state.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

class AdmittedUnitStatesTest {
    @Test fun replacementUnderTheSameLeaseStopsTheOldReaderAndTheNextReadSucceeds() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.states
        f.active.restore(f.node())
        assertEquals(UnitRead.Failed(Failure.NOT_ADMITTED), old.agents("acme", "app"))
        assertEquals(UnitRead.Failed(Failure.NOT_ADMITTED), old.activity("acme", "app", time))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitPage!!.states.agents("acme", "app") is UnitRead.Ready)
        assertEquals(1, f.calls)
        assertFalse(f.active.needsSignIn())
    }
    @Test fun replacementOrDisconnectDuringEitherReadCannotPublishItsAnswer() {
        for (activity in listOf(false, true)) for (disconnect in listOf(false, true)) {
            val f = Fixture()
            val reader = f.active.organizations().unitPage!!.states
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            val answer = if (activity) reader.activity("acme", "app", time) else reader.agents("acme", "app")
            assertEquals(UnitRead.Failed(Failure.NOT_ADMITTED), answer)
            if (!disconnect) assertFalse(f.active.needsSignIn())
        }
    }
    @Test fun expiryRemovesAdmissionButATemporaryFailureDoesNot() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture()
            f.reason = reason
            assertEquals(UnitRead.Failed(reason), f.active.organizations().unitPage!!.states.activity("acme", "app", time))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
    }
    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        private val store = MemoryCredentials()
        val lifecycle = CredentialLifecycle(store)
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        var during: () -> Unit = {}
        var reason: Failure? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val states = object : UnitStates {
                    override fun agents(org: String, team: String): UnitRead<List<AgentState>> {
                        calls++; during(); return reason?.let { UnitRead.Failed(it) } ?: UnitRead.Ready(emptyList())
                    }
                    override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> {
                        calls++; during(); return reason?.let { UnitRead.Failed(it) }
                            ?: UnitRead.Ready(ActivityPage(time, emptyList(), false, time))
                    }
                }
                override val unitPage = UnitPageReads(states)
            }
        }
    }
    companion object { const val time = "2026-12-04T10:00:00Z" }
}
