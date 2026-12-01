package agency.android.app.enrollment

import agency.android.app.admission.HomeNode
import agency.android.client.inbox.InboxSnapshot
import agency.android.client.pairing.*
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/** This boundary has no signing operation. Approval is read back from the selected org. */
internal class Enrollment(private val keys: DeviceKeys) {
    suspend fun read(node: HomeNode, scope: KeyScope, org: String): PairingStatus {
        val identity = keys.existing(scope) ?: return PairingStatus.NotRequested
        currentCoroutineContext().ensureActive()
        return pairingStatus(node.devices(), org, identity)
    }

    suspend fun request(node: HomeNode, scope: KeyScope, org: String, label: String): PairingStatus {
        val checkedLabel = deviceLabel(label)
        val snapshot = node.inbox()
        requireScope(snapshot, scope, org)
        currentCoroutineContext().ensureActive()
        val identity = keys.enroll(scope)
        currentCoroutineContext().ensureActive()
        val before = pairingStatus(node.devices(), org, identity)
        if (before != PairingStatus.NotRequested) return before
        currentCoroutineContext().ensureActive()
        node.requestDevice(checkedLabel, identity).check(identity)
        currentCoroutineContext().ensureActive()
        return pairingStatus(node.devices(), org, identity)
    }
}

internal fun requireScope(snapshot: InboxSnapshot, scope: KeyScope, org: String) {
    if (snapshot.me.account.id != scope.account || snapshot.me.isGuest || snapshot.me.orgs.none { it.id == org }) {
        throw AccountChanged()
    }
}

internal class AccountChanged : Exception("The admitted account or organization changed. Connect again.")
