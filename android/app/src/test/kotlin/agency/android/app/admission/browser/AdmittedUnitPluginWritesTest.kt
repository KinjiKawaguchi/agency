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

/** A write belongs to the admission it was started under: before it is sent a stale one is a failure, and after it a replaced one is not known. */
class AdmittedUnitPluginWritesTest {
    @Test fun aWriterTakenBeforeAReplacementSendsNothingAndFails() {
        val f = Fixture()
        val old = f.active.organizations().unitPage!!.pluginWrites!!
        f.active.restore(f.node())
        assertEquals(PluginWrite.Failed(Failure.NOT_ADMITTED), old.attach("acme", "app", "p", AttachInput()))
        assertEquals(PluginWrite.Failed(Failure.NOT_ADMITTED), old.detach("acme", "app", "p"))
        assertEquals(0, f.calls)
        assertTrue(f.active.organizations().unitPage!!.pluginWrites!!.attach("acme", "app", "p", AttachInput()) is PluginWrite.Done)
        assertEquals(1, f.calls); assertFalse(f.active.needsSignIn())
    }

    @Test fun aWriteWhoseAdmissionChangedWhileItWasOutIsNotKnown() {
        for (disconnect in listOf(true, false)) for (attach in listOf(true, false)) {
            val f = Fixture()
            val writes = f.active.organizations().unitPage!!.pluginWrites!!
            f.during = { if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node()) }
            val answer = if (attach) writes.attach("acme", "app", "p", AttachInput()) else writes.detach("acme", "app", "p")
            assertEquals("disconnect $disconnect attach $attach", PluginWrite.NotKnown, answer)
            assertEquals(1, f.calls)
        }
    }

    @Test fun aSignInEndEndsTheAdmissionAndNoOtherFailureDoes() {
        for (reason in listOf(Failure.TRANSPORT, Failure.NOT_ADMITTED)) {
            val f = Fixture(); f.result = PluginWrite.Failed(reason)
            assertEquals(PluginWrite.Failed(reason), f.active.organizations().unitPage!!.pluginWrites!!.detach("acme", "app", "p"))
            assertEquals(reason == Failure.NOT_ADMITTED, f.active.needsSignIn())
        }
    }

    @Test fun theNodesAnswersPassThroughAsTheyAre() {
        for (answer in listOf(PluginWrite.Done(null), PluginWrite.Done(Attached("p", 3600)), PluginWrite.Refused(409, "full"), PluginWrite.NotKnown)) {
            val f = Fixture(); f.result = answer
            assertEquals(answer, f.active.organizations().unitPage!!.pluginWrites!!.detach("acme", "app", "p"))
            assertFalse(f.active.needsSignIn())
        }
    }

    @Test fun theWriteReachesItsSourceWithTheOrgUnitPluginAndBodyItWasGiven() {
        val f = Fixture()
        val writes = f.active.organizations().unitPage!!.pluginWrites!!
        writes.attach("acme", "site", "q", AttachInput(7200))
        writes.detach("globex", "app", "p")
        assertEquals(listOf("attach acme/site/q 7200", "detach globex/app/p"), f.asked)
    }

    @Test fun whetherTheNodeTakesANoticeAndARequestIsWhatTheSourceSays() {
        for (takes in listOf(true, false)) {
            val f = Fixture(); f.takesActions = takes
            assertEquals(takes, f.active.organizations().unitPage!!.pluginWrites!!.offersRuleActions)
        }
    }

    private class Fixture {
        var takesActions = false
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        val asked = mutableListOf<String>()
        var during: () -> Unit = {}
        var result: PluginWrite? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                private val writes = object : UnitPluginWrites {
                    override val offersRuleActions get() = takesActions
                    override fun attach(org: String, unit: String, plugin: String, input: AttachInput): PluginWrite { calls++; asked += "attach $org/$unit/$plugin ${input.everySeconds}"; during(); return result ?: PluginWrite.Done(Attached(plugin, 3600)) }
                    override fun detach(org: String, unit: String, plugin: String): PluginWrite { calls++; asked += "detach $org/$unit/$plugin"; during(); return result ?: PluginWrite.Done(null) }
                }
                override val unitPage = UnitPageReads(NoUnitStates, pluginWrites = writes)
            }
        }
    }
}
