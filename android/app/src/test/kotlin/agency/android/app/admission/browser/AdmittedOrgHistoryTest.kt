package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.history.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

private fun page(org: String) = HistoryPage(org, emptyList(), false)

class AdmittedOrgHistoryTest {
    @Test fun aNodeThatDoesNotServeTheHistoryGivesNoReader() {
        assertNull(Fixture(serves = false).active.organizations().history)
    }

    @Test fun theReaderIsNotHandedOutAfterTheAdmissionEndedOrChanged() {
        val ended = Fixture()
        val orgs = ended.active.organizations()
        ended.lifecycle.forget(ended.address)
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { orgs.history }.reason)
        val replaced = Fixture()
        val before = replaced.active.organizations()
        replaced.active.restore(replaced.node())
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { before.history }.reason)
        assertFalse("a replaced delegate is not the sign-in's end", replaced.active.needsSignIn())
    }

    @Test fun aReplacedDelegateStopsTheOldReadAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().history!!
        f.active.restore(f.node())
        assertEquals(HistoryRead.Failed(Failure.NOT_ADMITTED), old.read("acme", null))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().history!!.read("acme", null) is HistoryRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun aDisconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().history!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(HistoryRead.Failed(Failure.NOT_ADMITTED), reader.read("acme", null))
        }
    }

    @Test fun onlyAnAdmissionFailureExpiresTheCredentialAndADeniedIsNeitherAFailureNorTheEnd() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.result = HistoryRead.Failed(reason)
            assertEquals(HistoryRead.Failed(reason), f.active.organizations().history!!.read("acme", null))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
        val denied = Fixture(); denied.result = HistoryRead.Denied
        assertEquals(HistoryRead.Denied, denied.active.organizations().history!!.read("acme", null))
        assertFalse(denied.active.needsSignIn())
    }

    @Test fun theReadReachesItsSourceWithTheOrgAndThePageItWasAskedFor() {
        val f = Fixture()
        val reader = f.active.organizations().history!!
        assertEquals(HistoryRead.Ready(page("acme")), reader.read("acme", null))
        assertEquals(HistoryRead.Ready(page("globex")), reader.read("globex", 7))
        assertEquals(listOf("acme" to null, "globex" to 7L), f.asked)
    }

    private class Fixture(private val serves: Boolean = true) {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        val asked = mutableListOf<Pair<String, Long?>>()
        var during: () -> Unit = {}
        var result: HistoryRead? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                override val history: OrgHistorySource? = if (serves) OrgHistorySource { org, after -> calls++; asked += org to after; during(); result ?: HistoryRead.Ready(page(org)) } else null
            }
        }
    }
}
