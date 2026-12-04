package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.outcomes.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

class AdmittedOutcomesCriteriaTest {
    @Test fun delegateReplacementUnderSameLeaseStopsOldTasksAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().outcomes!!
        f.active.restore(f.node())
        assertEquals(OutcomesRead.Failed(Failure.NOT_ADMITTED), old.read("acme"))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().outcomes!!.read("acme") is OutcomesRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }
    @Test fun disconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().outcomes!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(OutcomesRead.Failed(Failure.NOT_ADMITTED), reader.read("acme"))
            if (!disconnect) assertFalse(f.active.needsSignIn())
        }
    }
    @Test fun onlyAnAdmissionFailureExpiresTheCredential() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.reason = reason
            assertEquals(OutcomesRead.Failed(reason), f.active.organizations().outcomes!!.read("acme"))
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
                override val outcomes = object : OutcomeReads {
                    override fun read(org: String): OutcomesRead {
                        calls++; during()
                        return reason?.let { OutcomesRead.Failed(it) } ?: OutcomesRead.Ready(
                            Outcomes(org, 90, "2026-09-02", "2026-11-30", emptyList()))
                    }
                }
            }
        }
    }
}
