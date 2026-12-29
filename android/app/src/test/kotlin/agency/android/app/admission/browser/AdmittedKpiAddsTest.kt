package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.kpis.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

/** A new KPI belongs to the admission it was asked under: before it is sent a stale one is a failure, and after it a replaced one is not known. */
class AdmittedKpiAddsTest {
    private val signUps = NewKpi("Sign-ups", NewKpiUnit.COUNT, isHigherBetter = true)

    @Test fun anAdditionTakenBeforeAReplacementSendsNothingAndFails() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.kpiAdds!!
        f.active.restore(f.node())
        assertEquals(OrgChangeWrite.Failed(Failure.NOT_ADMITTED), old.add("acme", signUps))
        assertEquals(HeldKpisRead.Failed(Failure.NOT_ADMITTED), old.held("acme"))
        assertEquals(0, f.calls)
    }

    @Test fun anAdditionWhoseAdmissionChangedWhileItWasOutIsNotKnown() {
        val f = Fixture()
        val adds = f.active.organizations().unitPage!!.kpiAdds!!
        f.during = { f.lifecycle.forget(f.address) }
        assertEquals(OrgChangeWrite.NotKnown, adds.add("acme", signUps))
        assertEquals(1, f.calls)
    }

    @Test fun theAdditionReachesItsSourceWithWhatItWasGivenAndTheAnswerPassesThrough() {
        val f = Fixture()
        assertEquals(OrgChangeWrite.Held("h"), f.active.organizations().unitPage!!.kpiAdds!!.add("acme", signUps))
        assertEquals(listOf("acme" to signUps), f.asked)
        assertFalse(f.active.needsSignIn())
    }

    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        val asked = mutableListOf<Pair<String, NewKpi>>()
        var during: () -> Unit = {}
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val adds = object : OrgKpiAdds {
                    override fun held(org: String): HeldKpisRead { calls++; return HeldKpisRead.Denied }
                    override fun add(org: String, kpi: NewKpi): OrgChangeWrite { calls++; asked += org to kpi; during(); return OrgChangeWrite.Held("h") }
                }
                override val unitPage = UnitPageReads(NoUnitStates, kpiAdds = adds)
            }
        }
    }
}
