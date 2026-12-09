package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.plugins.PluginEntry
import agency.android.client.organization.plugins.PluginSwitch
import agency.android.client.organization.plugins.PluginListRead
import org.junit.Assert.*
import org.junit.Test

/** The plugins the node can run and the switch of each are the admitted delegate's alone, and a switch whose admission changed while it was out is not known, never failed or done. */
class AdmittedPluginsTest {
    private val address = NodeAddress.parse("https://example.test")
    private val store = MemoryCredentials()
    private val lifecycle = CredentialLifecycle(store)
    private val lease = lifecycle.begin(address)
    private val credential = KeptCredential(address, "alice", "fixture.token")
    private val active = AdmittedHomeNode(lease, lifecycle, "alice")
    private fun list(label: String) = PluginListRead.Ready(listOf(PluginEntry("p", label, "alerts", true, emptyList(), true)))
    private fun done(isOn: Boolean = true) = PluginSwitch.Done(PluginEntry("p", "Maintenance", "alerts", isOn, emptyList(), true))

    private fun install(read: () -> PluginListRead = { list("Maintenance") }, switch: (String, Boolean) -> PluginSwitch = { _, on -> done(on) }) =
        active.install(PluginsNode(read, switch), credential)

    @Test fun theListIsTheDelegatesAnswer() {
        install({ list("Maintenance") })
        assertEquals(list("Maintenance"), active.plugins())
        install({ PluginListRead.Denied })
        assertEquals(PluginListRead.Denied, active.plugins())
    }

    @Test fun aNodeThatCannotSayItsPluginsIsOneTheAppCannotUseForThis() {
        active.install(FakeNode(), credential)
        assertEquals(Failure.UPDATE_NODE, assertThrows(NodeFailure::class.java) { active.plugins() }.reason)
        assertEquals(PluginSwitch.Failed(Failure.UPDATE_NODE), active.switchPlugin("p", true))
        assertFalse(active.needsSignIn())
    }

    @Test fun aDisconnectedLeaseIsNotAskedForTheList() {
        var asked = 0
        install({ asked++; list("Maintenance") })
        lifecycle.forget(address)
        rejected { active.plugins() }
        assertEquals(0, asked)
    }

    @Test fun aDelegateReplacedDuringTheReadCannotPublishTheList() {
        active.restore(PluginsNode({ active.restore(PluginsNode({ list("Other") })); list("Maintenance") }))
        rejected { active.plugins() }
        assertFalse(active.needsSignIn())
        assertEquals(list("Other"), active.plugins())
    }

    @Test fun aSwitchIsSentToTheDelegateOnceAndItsAnswerIsPassedOn() {
        val asked = mutableListOf<String>()
        install(switch = { plugin, on -> asked += "$plugin $on"; done(on) })
        assertEquals(done(true), active.switchPlugin("p", true))
        assertEquals(done(false), active.switchPlugin("p", false))
        assertEquals(listOf("p true", "p false"), asked)
    }

    @Test fun aSwitchOfADisconnectedLeaseIsAFailureAndNothingIsSent() {
        var asked = 0
        install(switch = { _, on -> asked++; done(on) })
        lifecycle.forget(address)
        assertEquals(PluginSwitch.Failed(Failure.NOT_ADMITTED), active.switchPlugin("p", true))
        assertEquals(0, asked)
    }

    @Test fun aDisconnectDuringASwitchIsNotKnown() {
        install(switch = { _, on -> lifecycle.forget(address); done(on) })
        assertEquals(PluginSwitch.NotKnown, active.switchPlugin("p", true))
    }

    @Test fun aDelegateReplacedDuringASwitchIsNotKnownAndKeepsTheAdmission() {
        active.restore(PluginsNode({ list("Maintenance") }, { _, on ->
            active.restore(PluginsNode({ list("Other") }))
            done(on)
        }))
        assertEquals(PluginSwitch.NotKnown, active.switchPlugin("p", true))
        assertFalse(active.needsSignIn())
        assertEquals(list("Other"), active.plugins())
    }

    @Test fun aSignInEndedByTheNodeEndsTheAdmissionAndIsAFailure() {
        install(switch = { _, _ -> PluginSwitch.Failed(Failure.NOT_ADMITTED) })
        assertEquals(PluginSwitch.Failed(Failure.NOT_ADMITTED), active.switchPlugin("p", true))
        assertTrue(active.needsSignIn())
    }

    @Test fun aSignInEndedByTheNodeInTheReadEndsTheAdmission() {
        install({ throw NodeFailure(Failure.NOT_ADMITTED) })
        rejected { active.plugins() }
        assertTrue(active.needsSignIn())
    }

    @Test fun anAnswerThatIsNotKnownAndEveryOtherResultAreNotChangedAndKeepTheAdmission() {
        for (result in listOf(PluginSwitch.NotKnown, PluginSwitch.Refused(409, "no"), PluginSwitch.Refused(404, ""), PluginSwitch.Failed(Failure.TRANSPORT))) {
            install(switch = { _, _ -> result })
            assertEquals(result, active.switchPlugin("p", true))
            assertFalse(active.needsSignIn())
        }
    }

    @Test fun aFailureOfTheNodeThatIsNotASignInEndKeepsTheAdmission() {
        install({ throw NodeFailure(Failure.INVALID_RESPONSE) })
        assertEquals(Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { active.plugins() }.reason)
        assertFalse(active.needsSignIn())
    }

    private fun rejected(block: () -> Any?) {
        assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { block() }.reason)
    }
}

private class PluginsNode(
    private val read: () -> PluginListRead, private val switch: (String, Boolean) -> PluginSwitch = { _, on ->
        PluginSwitch.Done(PluginEntry("p", "Maintenance", "alerts", on, emptyList(), true))
    },
) : HomeNode by FakeNode(), PluginsHomeNode {
    override fun plugins(): PluginListRead = read()
    override fun switchPlugin(plugin: String, on: Boolean): PluginSwitch = switch(plugin, on)
}
