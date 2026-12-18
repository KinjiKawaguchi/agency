package agency.android.app.admission

import agency.android.client.held.HeldApprovalResult
import agency.android.client.held.HeldTermsResult

/** Optional reader and sender of the owner's approval of a held change, supplied by an admitted node adapter; toward a node that does not give `rootApprovals` neither reads nor sends anything. */
internal interface HeldApprovalsHomeNode {
    /** The terms of one waiting change, as the node answered; a node that takes no approvals, or a read that did not take, is a failure and nothing more. */
    fun heldApprovalTerms(org: String, handle: String): HeldTermsResult

    /** Sends the signed approval as it is: what the send came to, never an exception for a send that may have gone out. */
    fun sendHeldApproval(org: String, handle: String, signedApproval: String): HeldApprovalResult
}
