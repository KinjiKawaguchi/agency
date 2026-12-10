package agency.android.app.admission.browser

import agency.android.client.organization.recovery.RecoveryKeysRead
import agency.android.client.organization.recovery.RecoveryKeysSource

/** A read of the recovery keys must finish under the same admission and delegate that began it. */
internal class AdmittedRecoveryKeys(private val source: RecoveryKeysSource, private val boundary: OrganizationReadBoundary) : RecoveryKeysSource {
    override fun read(): RecoveryKeysRead =
        boundary.admitted({ RecoveryKeysRead.Failed(it) }, { (it as? RecoveryKeysRead.Failed)?.reason }) { source.read() }
}
