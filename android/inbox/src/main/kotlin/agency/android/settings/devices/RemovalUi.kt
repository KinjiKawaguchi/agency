package agency.android.settings.devices

import agency.android.client.pairing.QueuedCount
import agency.android.client.pairing.RemovalPlan

/** What the confirmation before a removal says: the device, where it is listed and what this app can do there, its pairing code, and the decisions the node holds (none when the log could not be read). */
data class RemovalConfirm(val device: DeviceRow, val plan: RemovalPlan, val pairingCode: String, val counts: QueuedCount?)

/** A short word at the foot of the list: what the removal came to, or that it did not. */
data class RemovalNotice(val text: String, val isError: Boolean = false)

/**
 * What the list shows of a removal: the confirmation that is up, the device whose confirmation is being prepared and the one that is being removed (its row says 「解除しています…」 and no other
 * 「登録を解除」 can be pressed), the lines kept under a row, and the notice at the foot.
 */
data class RemovalUiState(
    val confirming: RemovalConfirm? = null,
    val preparing: String? = null,
    val removing: String? = null,
    val notes: Map<String, List<String>> = emptyMap(),
    val notice: RemovalNotice? = null,
) {
    /** Whether a removal is going on or being prepared: nothing else is started meanwhile. */
    val isBusy: Boolean get() = confirming != null || preparing != null || removing != null
}

/** The removal as the list draws and drives it: [ownPublicKey] is this app's key (none: no row can be removed), and the callbacks are the host's. */
class DeviceRemovalUi(
    val ownPublicKey: String?, val orgNames: Map<String, String>, val state: RemovalUiState,
    val onAsk: (DeviceRow) -> Unit, val onConfirm: () -> Unit, val onCancel: () -> Unit, val onOpenInbox: () -> Unit,
    /** This app's pairing code, from its key (none until the key is read), and the way to ask to be added to an org: the inbox's pairing card, opened on it. */
    val ownCode: String? = null, val onAddTo: (String) -> Unit = {},
)
