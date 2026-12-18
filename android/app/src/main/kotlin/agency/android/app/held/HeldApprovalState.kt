package agency.android.app.held

/** Which held change an approval is of: the org and the node's handle for it. */
internal data class HeldChangeKey(val org: String, val handle: String)

/** What the screen of a held change shows of its approval; one at a time, and none until the person asks. */
internal sealed interface HeldApprovalState {
    data object Idle : HeldApprovalState

    /** The terms are being read: nothing is shown but that. */
    data class Reading(val change: HeldChangeKey) : HeldApprovalState

    /** The confirmation: [sentence] is the change as the library read it, in the screen's words, [terms] the node's text that was read and [orgName] the org as the person knows it. */
    data class Confirming(val change: HeldChangeKey, val terms: String, val sentence: String, val orgName: String) : HeldApprovalState

    /** The prompt and the send. */
    data class Sending(val change: HeldChangeKey) : HeldApprovalState

    /** The node signed the change as this version of the org's definition. */
    data class Done(val change: HeldChangeKey, val version: Long) : HeldApprovalState

    /** Nothing was sent: the terms could not be read or worded, the prompt was cancelled or the key could not sign, or the sign-in ended. */
    data class NothingSent(val change: HeldChangeKey) : HeldApprovalState

    /** The node refused, with its own reason made printable (none for a refusal that gives none). */
    data class Refused(val change: HeldChangeKey, val reason: String) : HeldApprovalState

    /** The send's answer did not come: the change may have been signed. */
    data class NotKnown(val change: HeldChangeKey) : HeldApprovalState
}

/** The change this state is of; none while nothing was asked. */
internal val HeldApprovalState.change: HeldChangeKey?
    get() = when (this) {
        HeldApprovalState.Idle -> null
        is HeldApprovalState.Reading -> change
        is HeldApprovalState.Confirming -> change
        is HeldApprovalState.Sending -> change
        is HeldApprovalState.Done -> change
        is HeldApprovalState.NothingSent -> change
        is HeldApprovalState.Refused -> change
        is HeldApprovalState.NotKnown -> change
    }

/** What a screen of [key] shows: the state when it is of that change, and nothing otherwise. */
internal fun HeldApprovalState.of(key: HeldChangeKey): HeldApprovalState = if (change == key) this else HeldApprovalState.Idle

/** The send is over, whether or not the node signed the change: what the node holds is to be read again when the person goes back. */
internal val HeldApprovalState.isFinished: Boolean get() = this is HeldApprovalState.Done || this is HeldApprovalState.NotKnown
