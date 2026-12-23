package agency.android.app.admission.browser

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.targets.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

/** A target change belongs to the admission it was started under: before it is sent a stale one is a failure, and after it a replaced one is not known. */
class AdmittedTargetChangesTest {
    @Test fun aChangeTakenBeforeAReplacementSendsNothingAndFails() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.targets!!
        f.active.restore(f.node())
        assertEquals(OrgChangeWrite.Failed(Failure.NOT_ADMITTED), old.set("acme", "app", "activation", "41.5", "2027-03-31"))
        assertEquals(OrgChangeWrite.Failed(Failure.NOT_ADMITTED), old.clear("acme", "app", "activation"))
        assertEquals(TargetChangesRead.Failed(Failure.NOT_ADMITTED), old.read("acme", "app"))
        assertEquals(0, f.calls)
        assertEquals(OrgChangeWrite.Held("h"), f.active.organizations().unitPage!!.targets!!.clear("acme", "app", "activation"))
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun aChangeWhoseAdmissionChangedWhileItWasOutIsNotKnown() {
        for (disconnect in listOf(true, false)) for (isClear in listOf(true, false)) {
            val f = Fixture()
            val targets = f.active.organizations().unitPage!!.targets!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            val answer = if (isClear) targets.clear("acme", "app", "activation") else targets.set("acme", "app", "activation", "41.5", "2027-03-31")
            assertEquals("disconnect $disconnect clear $isClear", OrgChangeWrite.NotKnown, answer)
            assertEquals(1, f.calls)
        }
    }

    @Test fun aSignInEndEndsTheAdmissionAndNoOtherFailureDoes() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.result = OrgChangeWrite.Failed(reason)
            assertEquals(OrgChangeWrite.Failed(reason), f.active.organizations().unitPage!!.targets!!.clear("acme", "app", "activation"))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
    }

    @Test fun theNodesAnswersPassThroughAsTheyAre() {
        for (answer in listOf(OrgChangeWrite.Held("h"), OrgChangeWrite.Changed(4), OrgChangeWrite.Refused(409, "same"), OrgChangeWrite.NotKnown)) {
            val f = Fixture(); f.result = answer
            assertEquals(answer, f.active.organizations().unitPage!!.targets!!.set("acme", "app", "activation", "41.5", "2027-03-31"))
            assertFalse(f.active.needsSignIn())
        }
    }

    @Test fun theChangeReachesItsSourceWithWhatItWasGiven() {
        val f = Fixture()
        val targets = f.active.organizations().unitPage!!.targets!!
        targets.set("acme", "site", "revenue", "-3", "2027-01-31")
        targets.clear("globex", "app", "activation")
        assertEquals(listOf("set acme/site revenue -3 2027-01-31", "clear globex/app activation"), f.asked)
    }

    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        val asked = mutableListOf<String>()
        var during: () -> Unit = {}
        var result: OrgChangeWrite? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val targets = object : UnitTargetChanges {
                    override fun read(org: String, unit: String): TargetChangesRead { calls++; return TargetChangesRead.Denied }
                    override fun set(org: String, unit: String, kpi: String, value: String, by: String): OrgChangeWrite {
                        calls++; asked += "set $org/$unit $kpi $value $by"; during(); return result ?: OrgChangeWrite.Held("h")
                    }
                    override fun clear(org: String, unit: String, kpi: String): OrgChangeWrite { calls++; asked += "clear $org/$unit $kpi"; during(); return result ?: OrgChangeWrite.Held("h") }
                }
                override val unitPage = UnitPageReads(NoUnitStates, targets = targets)
            }
        }
    }
}
