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

/** Each budget route's answer belongs to the admission and delegate that asked it, as the progress read's. */
class AdmittedBudgetsTest {
    private val routes: List<(BudgetReads) -> BudgetRead<*>> = listOf({ it.team("acme", "app") }, { it.units("acme") })

    @Test fun delegateReplacementUnderSameLeaseStopsOldReadsAndNewReadsWork() = routes.forEach { read ->
        val f = Fixture()
        val old = f.active.organizations().budgets!!
        f.active.restore(f.node())
        assertEquals(BudgetRead.Failed(Failure.NOT_ADMITTED), read(old))
        assertEquals(0, f.calls)
        assertTrue(read(f.active.organizations().budgets!!) is BudgetRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun disconnectOrReplacementDuringTheReadCannotPublish() = routes.forEach { read ->
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().budgets!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(BudgetRead.Failed(Failure.NOT_ADMITTED), read(reader))
            if (!disconnect) assertFalse(f.active.needsSignIn())
        }
    }

    @Test fun onlyAnAdmissionFailureExpiresTheCredential() = routes.forEach { read ->
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.reason = reason
            assertEquals(BudgetRead.Failed(reason), read(f.active.organizations().budgets!!))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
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
                override val budgets = object : BudgetReads {
                    override fun team(org: String, team: String) = answer(TeamBudget("2026-11-23",
                        BudgetPart(1.0, null, BudgetState.OK, false), BudgetPart(1.0, null, BudgetState.OK, false)))
                    override fun units(org: String) = answer(UnitBudgets("acme", "2026-11-23", "2026-11-24T12:00:00Z",
                        UnitBudget(null, 1.0, null, null, false, null, false), emptyList()))
                }
            }
        }
        private fun <T> answer(value: T): BudgetRead<T> { calls++; during(); return reason?.let { BudgetRead.Failed(it) } ?: BudgetRead.Ready(value) }
    }
}
