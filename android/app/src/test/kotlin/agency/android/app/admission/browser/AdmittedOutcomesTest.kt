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

/** The owner's numbers belong to the admission and delegate that asked them, as every other organization read does. */
class AdmittedOutcomesTest {
    @Test fun delegateReplacementUnderSameLeaseStopsOldReadsAndNewReadsWork() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.outcomes!!
        f.active.restore(f.node())
        assertEquals(OutcomesRead.Failed(Failure.NOT_ADMITTED), old.org("acme", 90))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitPage!!.outcomes!!.org("acme", 90) is OutcomesRead.Ready)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun disconnectOrReplacementDuringTheReadCannotPublish() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val reader = f.active.organizations().unitPage!!.outcomes!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            assertEquals(OutcomesRead.Failed(Failure.NOT_ADMITTED), reader.org("acme", 90))
            if (!disconnect) assertFalse(f.active.needsSignIn())
        }
    }

    @Test fun onlyAnAdmissionFailureExpiresTheCredential() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.reason = reason
            assertEquals(OutcomesRead.Failed(reason), f.active.organizations().unitPage!!.outcomes!!.org("acme", 90))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
    }

    @Test fun aReaderTakenBeforeAReplacementOrADisconnectHandsOutNoReaderOfTheNumbers() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val stale = f.active.organizations()
            if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node())
            assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { stale.outcomes }.reason)
            assertEquals(0, f.calls)
        }
    }

    @Test fun theAskReachesTheSourceAsItWasMade() {
        val f = Fixture()
        f.active.organizations().unitPage!!.outcomes!!.org("acme", 30)
        assertEquals(listOf("acme" to 30), f.asked)
    }

    @Test fun aRefusalOfTheNumbersIsTheReadsOwnAnswerAndExpiresNothing() {
        val f = Fixture(); f.denied = true
        assertEquals(OutcomesRead.Denied, f.active.organizations().unitPage!!.outcomes!!.org("acme", 90))
        assertFalse(f.active.needsSignIn())
    }

    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        var during: () -> Unit = {}
        var reason: Failure? = null
        var denied = false
        val asked = mutableListOf<Pair<String, Int>>()
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val outcomes = OutcomesReads { org, days ->
                    calls++; asked += org to days; during()
                    when {
                        reason != null -> OutcomesRead.Failed(reason!!)
                        denied -> OutcomesRead.Denied
                        else -> OutcomesRead.Ready(Outcomes(org, days, "2026-09-01", "2026-11-29", "2026-11-30T09:00:00Z", emptyList()))
                    }
                }
                override val unitPage = UnitPageReads(NoUnitStates, outcomes = outcomes)
            }
        }
    }
}
