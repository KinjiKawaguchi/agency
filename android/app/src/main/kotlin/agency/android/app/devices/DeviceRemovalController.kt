package agency.android.app.devices

import agency.android.app.signing.SigningContext
import agency.android.client.pairing.*
import agency.android.settings.SettingsWords
import agency.android.settings.devices.DeviceRemovalUi
import agency.android.settings.devices.DeviceRow
import agency.android.settings.devices.RemovalConfirm
import agency.android.settings.devices.RemovalNotice
import agency.android.settings.devices.RemovalRun
import agency.android.settings.devices.RemovalUiState
import agency.android.settings.devices.rowActionOf
import agency.android.settings.devices.RowAction
import agency.android.settings.devices.removalReport
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.time.Instant
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** What the screen gives the controller each time it asks something: the words and the org names as they are drawn, and the way to read the list again. */
internal class RemovalEnvironment(
    val words: SettingsWords, val orgNames: Map<String, String>, val reread: () -> Unit, val onOpenInbox: () -> Unit, val onAddTo: (String) -> Unit = {},
)

/**
 * The removal of a device, from the press on 「登録を解除」 to the list read again. It prepares the confirmation (the device's pairing code and the decisions the node holds, which it counts for the
 * device), and on confirmation signs and sends one change for each org that lists the device, one prompt each, through [RemovalRun]: it goes on only after the node took the change for the org
 * before, and a change is sent once. What it came to is said from the list read afterwards, never from the answers alone: nothing is shown as removed before the node stops listing the device.
 * Nothing here sends anything but the changes the person confirmed, and each is signed under a prompt of its own.
 */
internal class DeviceRemovalController(
    private val jobs: CoroutineScope,
    private val io: CoroutineDispatcher,
    private val ownPublicKey: () -> String?,
    private val devices: () -> DeviceList,
    private val log: () -> DecisionLog,
    private val now: () -> Instant,
    private val send: (String) -> DeviceChangeResult,
    private val pairingCodeOf: (String) -> String,
    private val sign: suspend (DeviceRemovalToSign) -> String,
    private val contextOf: (OrgRemoval) -> SigningContext,
    private val isCurrent: () -> Boolean,
) {
    var state by mutableStateOf(RemovalUiState())
        private set

    /** This app's own key, read once off the main thread; none until then (no row can be removed before it is known). */
    var own by mutableStateOf<String?>(null)
        private set

    /** This app's pairing code, read with the key. */
    var ownCode by mutableStateOf<String?>(null)
        private set

    init {
        jobs.launch(io) {
            own = runCatching { ownPublicKey() }.getOrNull()
            ownCode = own?.let { key -> runCatching { pairingCodeOf(key) }.getOrNull() }
        }
    }

    /** The list's view of a removal: what to draw and the callbacks that drive it. */
    fun ui(list: DeviceList, environment: RemovalEnvironment): DeviceRemovalUi =
        DeviceRemovalUi(own, environment.orgNames, state, { row -> ask(row, list, environment) }, { confirm(environment) }, ::cancel, environment.onOpenInbox, ownCode, environment.onAddTo)

    private fun ask(row: DeviceRow, list: DeviceList, environment: RemovalEnvironment) {
        val key = own ?: return
        if (state.isBusy || row.isThisDevice) return
        val action = rowActionOf(row, list, key, environment.orgNames, environment.words) as? RowAction.Remove ?: return
        state = state.copy(preparing = row.publicKey, notice = null, notes = state.notes - row.publicKey)
        jobs.launch(io) {
            try {
                val code = pairingCodeOf(row.publicKey)
                // The count is of the decisions the node holds; a log that cannot be read says nothing here, and the person still sees the rest.
                val counts = runCatching { queuedCount(log(), action.plan.orgs) }.getOrNull()
                if (isCurrent()) state = state.copy(preparing = null, confirming = RemovalConfirm(row, action.plan, code, counts))
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { state = state.copy(preparing = null, notice = RemovalNotice(environment.words.text("devices.remove.failed"), isError = true)) }
        }
    }

    private fun cancel() { state = state.copy(confirming = null) }

    private fun confirm(environment: RemovalEnvironment) {
        val confirmed = state.confirming ?: return
        state = state.copy(confirming = null, removing = confirmed.device.publicKey, notice = null)
        jobs.launch(io) {
            try { remove(confirmed, environment) }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { finish(confirmed.device.publicKey, notes = emptyList(), notice = RemovalNotice(environment.words.text("devices.remove.failed"), isError = true), environment = environment) }
        }
    }

    private suspend fun remove(confirmed: RemovalConfirm, environment: RemovalEnvironment) {
        val device = confirmed.device
        val key = own ?: throw IllegalStateException("no key")
        // The plan is made again from the list as it is now: a device that has already left every org has nothing to sign, and one this app cannot sign for is not removed from here.
        val plan = removalPlanOf(devices(), device.publicKey, key)
        if (plan.orgs.isEmpty() || !plan.isRemovable) {
            val report = removalReport(device.name, device.publicKey, plan, emptyList(), devices(), environment.orgNames, environment.words)
            return finish(device.publicKey, report.notes, report.notice, environment)
        }
        var run = RemovalRun.of(plan)
        val total = plan.signedIn.size
        var position = 0
        var couldNotSign = false
        while (!run.isOver) {
            if (!isCurrent()) return
            val removal = checkNotNull(run.next)
            position++
            val toSign = DeviceRemovalToSign(contextOf(removal), removal, device.name, now().toString(), environment.orgNames[removal.org] ?: removal.org, position, total, confirmed.pairingCode)
            val document = try { sign(toSign) }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (_: DeviceRemovalCancelled) { run = run.notSigned(); break }
            catch (_: DeviceRemovalUnavailable) { couldNotSign = true; run = run.notSigned(); break }
            run = run.sent(send(document))
        }
        val after = runCatching { devices() }.getOrNull()
        val report = removalReport(device.name, device.publicKey, plan, run.steps, after, environment.orgNames, environment.words)
        val notice = report.notice ?: if (couldNotSign) RemovalNotice(environment.words.text("devices.remove.failed"), isError = true) else null
        finish(device.publicKey, report.notes, notice, environment)
    }

    private fun finish(key: String, notes: List<String>, notice: RemovalNotice?, environment: RemovalEnvironment) {
        state = state.copy(removing = null, notes = if (notes.isEmpty()) state.notes - key else state.notes + (key to notes), notice = notice)
        environment.reread()
    }
}

/** The pairing code of a device's key, as the person reads it on both devices; the protocol library makes it, and a key it cannot read gives none. */
internal fun pairingCodeOfKey(publicKey: String): String = try {
    uniffi.agency_client_protocol.publicKeyDetails(publicKey).pairingCode
} catch (_: Exception) { throw DeviceRemovalUnavailable() }
catch (_: LinkageError) { throw DeviceRemovalUnavailable() }
