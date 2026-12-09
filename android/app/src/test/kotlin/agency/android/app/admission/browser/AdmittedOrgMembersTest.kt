package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.members.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

private fun people(org: String) = OrgPeople(org, emptyList(), emptyList(), emptyList())

class AdmittedOrgMembersTest {

    @Test fun aNodeThatDoesNotServeThePeopleGivesNoReader() {
        val f = Fixture(serves = false)
        assertNull(f.active.organizations().members)
    }

    @Test fun theReaderIsNotHandedOutAfterTheAdmissionEndedOrChanged() {
        val ended = Fixture()
        val orgs = ended.active.organizations()
        ended.lifecycle.forget(ended.address)
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { orgs.members }.reason)
        val replaced = Fixture()
        val before = replaced.active.organizations()
        replaced.active.restore(replaced.node())
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { before.members }.reason)
        assertFalse("a replaced delegate is not the sign-in's end", replaced.active.needsSignIn())
    }

    @Test fun aReplacedDelegateStopsTheOldReadAndNewReadWorks() {
        val f = Fixture()
        val old = f.active.organizations().members!!
        f.active.restore(f.node())
        assertEquals(MembersRead.Failed(Failure.NOT_ADMITTED), old.read("acme"))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().members!!.read("acme") is MembersRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun aDisconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().members!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(MembersRead.Failed(Failure.NOT_ADMITTED), reader.read("acme"))
        }
    }

    @Test fun onlyAnAdmissionFailureExpiresTheCredentialAndADeniedIsNeitherAFailureNorTheEnd() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.result = MembersRead.Failed(reason)
            assertEquals(MembersRead.Failed(reason), f.active.organizations().members!!.read("acme"))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
        val denied = Fixture(); denied.result = MembersRead.Denied
        assertEquals(MembersRead.Denied, denied.active.organizations().members!!.read("acme"))
        assertFalse(denied.active.needsSignIn())
    }

    @Test fun theReadReachesItsSourceWithTheOrgItWasAskedForAndItsAnswerIsForThatOrg() {
        val f = Fixture()
        val reader = f.active.organizations().members!!
        assertEquals(MembersRead.Ready(people("acme")), reader.read("acme"))
        assertEquals(MembersRead.Ready(people("globex")), reader.read("globex"))
        assertEquals(listOf("acme", "globex"), f.asked)
    }

    private class Fixture(private val serves: Boolean = true) {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        val asked = mutableListOf<String>()
        var during: () -> Unit = {}
        var result: MembersRead? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                override val members: OrgMembersSource? = if (serves) OrgMembersSource { org -> calls++; asked += org; during(); result ?: MembersRead.Ready(people(org)) } else null
            }
        }
    }
}
