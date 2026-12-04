package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

class AdmittedUnitBudgetTest {
    @Test fun delegateReplacementUnderSameLeaseStopsOldTasksAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().unitBudgets!!
        f.active.restore(f.node())
        assertEquals(BudgetRead.Failed(Failure.NOT_ADMITTED), old.units("acme"))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitBudgets!!.units("acme") is BudgetRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }
    @Test fun disconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().unitBudgets!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(BudgetRead.Failed(Failure.NOT_ADMITTED), reader.units("acme"))
            if (!disconnect) assertFalse(f.active.needsSignIn())
        }
    }
    @Test fun onlyAnAdmissionFailureExpiresTheCredential() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.reason = reason
            assertEquals(BudgetRead.Failed(reason), f.active.organizations().unitBudgets!!.units("acme"))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
    }
    @Test fun teamAndFundingReadsHaveTheSameBoundaryAndCannotExpireReplacement() {
        for (funding in listOf(false, true)) {
            val f = Fixture(); val old = f.active.organizations().unitBudgets!!
            f.during = { f.active.restore(f.node()) }; f.reason = Failure.NOT_ADMITTED
            val answer = if (funding) old.funding("acme") else old.team("acme", "app")
            assertEquals(BudgetRead.Failed(Failure.NOT_ADMITTED), answer)
            assertFalse(f.active.needsSignIn())
            f.during = {}; f.reason = null
            val fresh = f.active.organizations().unitBudgets!!
            assertTrue((if (funding) fresh.funding("acme") else fresh.team("acme", "app")) is BudgetRead.Ready)
            assertEquals(BudgetRead.Failed(Failure.NOT_ADMITTED), if (funding) old.funding("acme") else old.team("acme", "app"))
            assertEquals(2, f.calls)
        }
    }
    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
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
                override val unitBudgets = object : UnitBudgetReads {
                    override fun units(org: String): BudgetRead<UnitBudgets> = answer(UnitBudgets(org, "2026-11-23", BudgetAmount(0.0, null, null, false), emptyList()))
                    override fun team(org: String, team: String): BudgetRead<TeamBudget> = answer(TeamBudget("2026-11-23", BudgetAmount(0.0, null, "ok", false)))
                    override fun funding(org: String): BudgetRead<BudgetFunding> = answer(BudgetFunding(emptyList(), emptyMap()))
                    private fun <T> answer(value: T): BudgetRead<T> {
                        calls++; during()
                        return reason?.let { BudgetRead.Failed(it) } ?: BudgetRead.Ready(value)
                    }
                }
            }
        }
    }
}
