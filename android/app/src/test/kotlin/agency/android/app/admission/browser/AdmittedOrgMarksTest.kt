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

class AdmittedOrgMarksTest {
    @Test fun aReplacedDelegateStopsTheOldReadAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.marks!!
        f.active.restore(f.node())
        assertEquals(MarksRead.Failed(Failure.NOT_ADMITTED), old.read("acme"))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitPage!!.marks!!.read("acme") is MarksRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun aDisconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().unitPage!!.marks!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(MarksRead.Failed(Failure.NOT_ADMITTED), reader.read("acme"))
        }
    }

    @Test fun onlyAnAdmissionFailureExpiresTheCredentialAndADeniedIsNeitherAFailureNorTheEnd() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.result = MarksRead.Failed(reason)
            assertEquals(MarksRead.Failed(reason), f.active.organizations().unitPage!!.marks!!.read("acme"))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
        val denied = Fixture(); denied.result = MarksRead.Denied
        assertEquals(MarksRead.Denied, denied.active.organizations().unitPage!!.marks!!.read("acme"))
        assertFalse(denied.active.needsSignIn())
    }

    @Test fun theReadReachesItsSourceWithTheOrgItWasAskedForAndItsAnswerIsForThatOrg() {
        val f = Fixture()
        val reader = f.active.organizations().unitPage!!.marks!!
        assertEquals(MarksRead.Ready("acme", setOf("dev")), reader.read("acme"))
        assertEquals(MarksRead.Ready("globex", setOf("dev")), reader.read("globex"))
        assertEquals(listOf("acme", "globex"), f.asked)
    }

    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        val asked = mutableListOf<String>()
        var during: () -> Unit = {}
        var result: MarksRead? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val marks = OrgMarks { org -> calls++; asked += org; during(); result ?: MarksRead.Ready(org, setOf("dev")) }
                override val unitPage = UnitPageReads(NoUnitStates, marks = marks)
            }
        }
    }
}
