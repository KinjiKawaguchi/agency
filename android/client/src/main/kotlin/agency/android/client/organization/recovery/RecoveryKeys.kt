package agency.android.client.organization.recovery

import agency.android.client.node.Failure
import agency.android.client.node.ID_FORM

/** What the node says of one org's recovery key: it exists, it does not, or the node did not say (an older node, or no answer in the form expected). Never "none" for a node that did not say. */
enum class RecoveryKeyState { MADE, NOT_MADE, NOT_KNOWN }

/** The recovery key of one org whose root key the node holds, and when the version that set the current key was signed, when the node said it. */
data class OrgRecoveryKey(val org: String, val label: String, val state: RecoveryKeyState, val madeAt: String? = null) {
    /**
     * The command that makes the key, or replaces one that is there. An id the node would not have made is never put into a command to paste: the command then names no org.
     */
    val command: String
        get() = if (!ID_FORM.matches(org)) "agency root-recovery" else "agency root-recovery --org $org" + if (state == RecoveryKeyState.MADE) " --replace" else ""
}

/**
 * The state one row says for several orgs: the worst first, since a missing key is what the owner has to act on, then one the node did not answer for, then a key that is there; none for no org.
 */
fun worstOf(keys: List<OrgRecoveryKey>): RecoveryKeyState? =
    listOf(RecoveryKeyState.NOT_MADE, RecoveryKeyState.NOT_KNOWN, RecoveryKeyState.MADE).firstOrNull { state -> keys.any { it.state == state } }

/** What the node answered the owner's read of the orgs' recovery keys: the orgs whose root key it holds, that it is not the viewer's to read, or a failure. */
sealed interface RecoveryKeysRead {
    data class Ready(val keys: List<OrgRecoveryKey>) : RecoveryKeysRead
    data object Denied : RecoveryKeysRead
    data class Failed(val reason: Failure) : RecoveryKeysRead
}

/** The owner's read of whether each org this node holds the root key of has a recovery key (`recoveryKey` of each org in `GET /api/me`); absent for an adapter that cannot read it. */
fun interface RecoveryKeysSource {
    fun read(): RecoveryKeysRead
}
