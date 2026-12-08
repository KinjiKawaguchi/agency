package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.tasks.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

class AdmittedUnitTasksTest {
    @Test fun delegateReplacementUnderSameLeaseStopsOldTasksAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.tasks!!
        f.active.restore(f.node())
        assertEquals(TasksRead.Failed(Failure.NOT_ADMITTED), old.read("acme"))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitPage!!.tasks!!.read("acme") is TasksRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }
    @Test fun disconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().unitPage!!.tasks!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(TasksRead.Failed(Failure.NOT_ADMITTED), reader.read("acme"))
            if (!disconnect) assertFalse(f.active.needsSignIn())
        }
    }
    @Test fun onlyAnAdmissionFailureExpiresTheCredential() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.reason = reason
            assertEquals(TasksRead.Failed(reason), f.active.organizations().unitPage!!.tasks!!.read("acme"))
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
                private val tasks = UnitTasks {
                    calls++; during()
                    reason?.let { TasksRead.Failed(it) } ?: TasksRead.Ready(OrgTasks("acme", emptyList(), emptySet()))
                }
                override val unitPage = UnitPageReads(NoUnitStates, tasks = tasks)
            }
        }
    }
}
