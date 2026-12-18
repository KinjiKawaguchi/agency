package agency.android.app.devices

import agency.android.app.enrollment.KeyScope
import agency.android.app.signing.SigningContext
import agency.android.client.node.Failure
import agency.android.client.pairing.*
import agency.android.settings.SettingsWords
import java.time.Instant
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

/**
 * The removal of a device from the settings, driven the way the list drives it. Everything is a fake: the list, the log, the prompt and the node are in this file, the keys are strings, and a
 * "send" is a line in a list. A removal is permanent, so none of these tests may reach a node or an org.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class DeviceRemovalControllerTest {
    private val own = "KEY-own"
    private val words = SettingsWords.forLanguage("ja")
    private val names = mapOf("acme" to "Acme", "studio" to "Studio")

    private fun listOf(vararg listed: Pair<String, List<String>>) = DeviceList(
        listed.map { (org, keys) -> OrgDevices(org, keys.map { Device("$org-${it.lowercase()}", it, it.removePrefix("KEY-")) }) }, emptyList())
    private val both = listOf("acme" to listOf(own, "KEY-pc", "KEY-ph"), "studio" to listOf(own, "KEY-pc"))

    private class Fixture(scope: TestScope, var devices: DeviceList, val authenticate: (Int) -> Unit = {}, val results: (String) -> DeviceChangeResult = { DeviceChangeResult.Taken(DeviceChangeOutcome.APPLIED, null) }) {
        val sent = mutableListOf<String>()
        val signed = mutableListOf<DeviceRemovalToSign>()
        var rereads = 0
        var log: DecisionLog = DecisionLog(emptyList(), isFull = false)
        val dispatcher = UnconfinedTestDispatcher(scope.testScheduler)
        /** The node takes a change: the device is no longer listed in that org when the list is read next. */
        private fun leave(org: String) { devices = DeviceList(devices.orgs.map { if (it.org == org) it.copy(devices = it.devices.filter { device -> device.publicKey != "KEY-pc" }) else it }, emptyList()) }
        val controller = DeviceRemovalController(
            jobs = scope, io = dispatcher, ownPublicKey = { "KEY-own" }, devices = { devices }, log = { log }, now = { Instant.parse("2026-12-10T09:00:00Z") },
            send = { document -> sent += document; results(document).also { if (it is DeviceChangeResult.Taken) leave(document.removePrefix("doc-")) } }, pairingCodeOf = { "CODE-$it" },
            sign = { toSign -> signed += toSign; authenticate(signed.size); "doc-${toSign.removal.org}" },
            contextOf = { SigningContext(KeyScope("https://node.test", "alice"), "session", it.org, checkNotNull(it.signerId), "KEY-own") },
            isCurrent = { true },
        )
    }

    private fun Fixture.row(key: String) = agency.android.settings.devices.deviceRows(devices, "KEY-own").first { it.publicKey == key }
    private fun Fixture.ui(names: Map<String, String>, words: SettingsWords) = controller.ui(devices, RemovalEnvironment(words, names, { rereads++ }, {}))

    @Test fun askingPreparesTheConfirmationWithThePairingCodeAndTheCountAndSendsNothing() = runTest {
        val f = Fixture(this, both)
        f.log = DecisionLog(listOf(LoggedDecision("acme", "acme-key-pc", true), LoggedDecision("acme", null, true), LoggedDecision("studio", "studio-key-own", true)), isFull = false)
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        val confirm = checkNotNull(f.controller.state.confirming)
        assertEquals("CODE-KEY-pc", confirm.pairingCode)
        assertEquals(QueuedCount(1, 1, 1, false), confirm.counts)
        assertEquals(listOf("acme", "studio"), confirm.plan.orgs.map { it.org })
        assertTrue(f.sent.isEmpty() && f.signed.isEmpty())
    }

    @Test fun theUiCarriesThisAppsPairingCodeFromItsKeyAndHandsAnOrgOverToTheEnvironment() = runTest {
        val f = Fixture(this, both)
        val handedOver = mutableListOf<String>()
        val ui = f.controller.ui(f.devices, RemovalEnvironment(words, names, {}, {}, { handedOver += it }))
        assertEquals("CODE-KEY-own", ui.ownCode)
        ui.onAddTo("studio")
        assertEquals(listOf("studio"), handedOver)
    }

    @Test fun aLogThatCannotBeReadStillOpensTheConfirmationWithoutACount() = runTest {
        val f = Fixture(this, both)
        val broken = DeviceRemovalController(this, f.dispatcher, { "KEY-own" }, { both }, { throw IllegalStateException("no log") }, { Instant.EPOCH },
            { DeviceChangeResult.NotKnown }, { "CODE" }, { "doc" }, { SigningContext(KeyScope("https://node.test", "alice"), "s", it.org, checkNotNull(it.signerId), "KEY-own") }, { true })
        broken.ui(both, RemovalEnvironment(words, names, {}, {})).onAsk(f.row("KEY-pc"))
        assertNull(broken.state.confirming?.counts)
        assertNotNull(broken.state.confirming)
    }

    @Test fun thisAppsOwnRowAndAnotherRowWhileOneIsBusyAreNotAsked() = runTest {
        val f = Fixture(this, both)
        val ui = f.ui(names, words)
        ui.onAsk(f.row("KEY-own"))
        assertNull(f.controller.state.confirming)
        ui.onAsk(f.row("KEY-pc"))
        assertNotNull(f.controller.state.confirming)
        f.ui(names, words).onAsk(f.row("KEY-ph"))
        assertEquals("KEY-pc", f.controller.state.confirming?.device?.publicKey)
    }

    @Test fun cancellingTheConfirmationSendsNothingAndLeavesNothingBusy() = runTest {
        val f = Fixture(this, both)
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.ui(names, words).onCancel()
        assertEquals(agency.android.settings.devices.RemovalUiState(), f.controller.state)
        assertTrue(f.sent.isEmpty() && f.signed.isEmpty())
    }

    @Test fun confirmingSignsOnePromptForEachOrgInOrderSendsEachOnceAndReadsTheListAgain() = runTest {
        val f = Fixture(this, both)
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.ui(names, words).onConfirm()
        assertEquals(listOf("doc-acme", "doc-studio"), f.sent)
        assertEquals(listOf(1 to 2, 2 to 2), f.signed.map { it.position to it.total })
        assertEquals(listOf("Acme", "Studio"), f.signed.map { it.orgName })
        assertEquals(listOf("CODE-KEY-pc", "CODE-KEY-pc"), f.signed.map { it.pairingCode })
        assertEquals("pc", f.signed.first().label)
        assertEquals(1, f.rereads)
        assertNull(f.controller.state.removing)
        assertEquals(words.text("devices.remove.removed", "label" to "pc"), f.controller.state.notice?.text)
    }

    @Test fun cancellingTheSecondPromptStopsThereKeepsTheFirstAndTellsWhichOrgWaits() = runTest {
        val f = Fixture(this, both, authenticate = { if (it == 2) throw DeviceRemovalCancelled() })
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.ui(names, words).onConfirm()
        assertEquals(listOf("doc-acme"), f.sent)
        assertEquals(listOf(words.text("devices.remove.waitingFor", "orgs" to "Studio")), f.controller.state.notes["KEY-pc"])
        assertEquals(words.text("devices.remove.removedFrom", "label" to "pc", "orgs" to "Acme"), f.controller.state.notice?.text)
    }

    @Test fun cancellingTheFirstPromptSendsNothingAndSaysNothing() = runTest {
        val f = Fixture(this, both, authenticate = { throw DeviceRemovalCancelled() })
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.ui(names, words).onConfirm()
        assertTrue(f.sent.isEmpty())
        assertNull(f.controller.state.notice)
        assertTrue(f.controller.state.notes.isEmpty())
        assertNull(f.controller.state.removing)
    }

    @Test fun aKeyThatCannotSignSendsNothingAndSaysTheRemovalFailed() = runTest {
        val f = Fixture(this, both, authenticate = { throw DeviceRemovalUnavailable() })
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.ui(names, words).onConfirm()
        assertTrue(f.sent.isEmpty())
        assertEquals(RemovalNoticeOf(words.text("devices.remove.failed"), true), f.controller.state.notice?.let { RemovalNoticeOf(it.text, it.isError) })
    }

    @Test fun aRefusalStopsTheRunAndTheOrgsAfterItAreNotTried() = runTest {
        val f = Fixture(this, both, results = { DeviceChangeResult.Refused(409, "the root's node says no") })
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.ui(names, words).onConfirm()
        assertEquals(listOf("doc-acme"), f.sent)
        assertEquals(1, f.signed.size)
        assertTrue(f.controller.state.notice?.isError == true)
    }

    @Test fun aSignInThatEndedBeforeTheWriteStopsTheRunToo() = runTest {
        val f = Fixture(this, both, results = { DeviceChangeResult.Failed(Failure.NOT_ADMITTED) })
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.ui(names, words).onConfirm()
        assertEquals(1, f.sent.size)
    }

    @Test fun aDeviceThatLeftEveryOrgBeforeTheConfirmationHasNothingToSign() = runTest {
        val f = Fixture(this, both)
        f.ui(names, words).onAsk(f.row("KEY-pc"))
        f.devices = listOf("acme" to listOf(own, "KEY-ph"), "studio" to listOf(own))
        f.ui(names, words).onConfirm()
        assertTrue(f.sent.isEmpty() && f.signed.isEmpty())
        assertEquals(1, f.rereads)
    }

    private data class RemovalNoticeOf(val text: String, val isError: Boolean)
}
