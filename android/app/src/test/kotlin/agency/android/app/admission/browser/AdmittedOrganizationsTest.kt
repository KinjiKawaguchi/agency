package agency.android.app.admission.browser

import kotlinx.coroutines.flow.*

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import org.junit.Assert.*
import org.junit.Test

class AdmittedOrganizationsTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")
    private val source = TestOrganizations()
    private val node = OrganizationNode { source }

    init { active.install(node, credential) }

    @Test fun sameAccountUsesOneReaderAndKeepsPerOrganizationAnswers() {
        val reader = active.organizations()
        assertSame(reader, active.organizations())
        assertEquals(1, node.discoveries)
        assertEquals("alice", reader.account)
        assertFalse(reader.isGuest)
        assertEquals(source.organizations, reader.organizations)
        source.answer = { if (it == "acme") ChartRead.Denied else ChartRead.Unsupported }
        assertEquals(ChartRead.Denied, reader.chart("acme"))
        assertEquals(ChartRead.Unsupported, reader.chart("other"))
    }

    @Test fun wrongAccountAndGuestCannotDiscoverOrganizations() {
        for (viewer in listOf(TestOrganizations(account = "bob"), TestOrganizations(isGuest = true))) {
            active.install(OrganizationNode { viewer }, credential)
            rejected { active.organizations() }
            assertTrue(active.needsSignIn())
            assertNull(store.read(address))
        }
    }

    @Test fun disconnectedLeaseCannotStartOrFinishDiscovery() {
        lifecycle.forget(address)
        rejected { active.organizations() }
        assertEquals(0, node.discoveries)
    }

    @Test fun replacedDelegateDuringDiscoveryCannotPublishItsList() {
        active.restore(OrganizationNode {
            active.restore(OrganizationNode { TestOrganizations() })
            source
        })
        rejected { active.organizations() }
        assertFalse(active.needsSignIn())
        assertNotNull(store.read(address))
        assertEquals("alice", active.organizations().account)
    }

    @Test fun disconnectDuringDiscoveryCannotPublishItsList() {
        active.restore(OrganizationNode { lifecycle.forget(address); source })
        rejected { active.organizations() }
    }

    @Test fun oldReaderCannotReadAfterReplacementAndNewReaderHasFreshDenialScope() {
        val reader = active.organizations()
        val fresh = TestOrganizations()
        active.restore(OrganizationNode { fresh })
        assertEquals(ChartRead.Failed(Failure.NOT_ADMITTED), reader.chart("acme"))
        assertEquals(0, source.reads)
        rejected { reader.organizations }
        rejected { reader.account }
        rejected { reader.isGuest }
        val renewed = active.organizations()
        assertNotSame(reader, renewed)
        assertEquals(ChartRead.Ready(fresh.chart), renewed.chart("acme"))
        assertFalse(active.needsSignIn())
    }

    @Test fun replacementWhileChartIsReadDiscardsTheCompletedAnswer() {
        val reader = active.organizations()
        source.answer = { active.restore(OrganizationNode { TestOrganizations() }); ChartRead.Ready(source.chart) }
        assertEquals(ChartRead.Failed(Failure.NOT_ADMITTED), reader.chart("acme"))
        assertFalse(active.needsSignIn())
        assertNotNull(store.read(address))
    }

    @Test fun disconnectWhileChartIsReadDiscardsTheCompletedAnswer() {
        val reader = active.organizations()
        source.answer = { lifecycle.forget(address); ChartRead.Ready(source.chart) }
        assertEquals(ChartRead.Failed(Failure.NOT_ADMITTED), reader.chart("acme"))
    }

    @Test fun disconnectedReaderDoesNotStartAnotherChartRead() {
        val reader = active.organizations()
        lifecycle.forget(address)
        assertEquals(ChartRead.Failed(Failure.NOT_ADMITTED), reader.chart("acme"))
        assertEquals(0, source.reads)
        rejected { reader.organizations }
    }

    @Test fun expiredChartAnswerRemovesAdmissionButOtherFailuresDoNot() {
        for (reason in listOf(Failure.REJECTED, Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            source.answer = { ChartRead.Failed(reason) }
            assertEquals(ChartRead.Failed(reason), active.organizations().chart("acme"))
            assertEquals(reason == Failure.NOT_ADMITTED, active.needsSignIn())
            assertEquals(reason == Failure.NOT_ADMITTED, store.read(address) == null)
        }
    }

    @Test fun thrownExpiryAlsoRemovesAdmission() {
        val reader = active.organizations()
        source.answer = { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertEquals(ChartRead.Failed(Failure.NOT_ADMITTED), reader.chart("acme"))
        assertTrue(active.needsSignIn())
    }

    @Test fun expiredDiscoveryAndUnsupportedPortAreNotAnEmptyList() {
        active.restore(FakeNode())
        assertEquals(Failure.UPDATE_NODE, assertThrows(NodeFailure::class.java) { active.organizations() }.reason)
        active.restore(OrganizationNode { throw NodeFailure(Failure.NOT_ADMITTED) })
        rejected { active.organizations() }
        assertTrue(active.needsSignIn())
    }

    private fun rejected(block: () -> Any?) {
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { block() }.reason)
    }
}

private class OrganizationNode(private val discover: () -> Organizations) : HomeNode by FakeNode(), OrganizationHomeNode {
    override val organizationSession: StateFlow<Any> = MutableStateFlow<Any>(Any()).asStateFlow()
    var discoveries = 0
    override fun organizations(): Organizations { discoveries++; return discover() }
}

private class TestOrganizations(override val account: String = "alice", override val isGuest: Boolean = false) : Organizations {
    override val organizations = listOf(OrganizationRef("acme", "Acme"), OrganizationRef("other", "Other"))
    val chart = OrganizationChart("acme", "Acme", 1, 2, null, null, emptyList(), emptyList())
    var answer: (String) -> ChartRead = { ChartRead.Ready(chart) }
    var reads = 0
    override fun chart(org: String): ChartRead { reads++; return answer(org) }
}
