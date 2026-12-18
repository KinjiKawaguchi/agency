package agency.android.client.held

import agency.android.client.node.Failure

/**
 * The owner's approval of one change the root's node holds (`docs/protocol.md`, "An approval of a held change"). Only an owner's session on a node that gives `rootApprovals` in `/api/me` has
 * one; toward any other node there is none to offer. The terms and the signed approval are the node's and the signing library's texts, passed as they are: this client reads neither.
 */
interface HeldApprovals {
    /** `GET /api/orgs/<org>/root-changes/<id>/approval`: the terms of one waiting change, for the signing library to read. */
    fun terms(org: String, handle: String): HeldTermsResult

    /** `POST /api/orgs/<org>/root-changes/<id>/approve`: the signed approval, sent once and never again by itself. */
    fun approve(org: String, handle: String, signedApproval: String): HeldApprovalResult
}

/** What the terms came to: [Read] is the node's text; [Refused] its status and reason (made printable and cut); [Failed] a read that did not take. */
sealed interface HeldTermsResult {
    data class Read(val json: String) : HeldTermsResult
    data class Refused(val status: Int, val reason: String) : HeldTermsResult
    data class Failed(val reason: Failure) : HeldTermsResult
}

/**
 * What an approval came to. [Signed] is a 200 whose answer names the version the node signed the change in; [Refused] is the node's refusal (its status and reason, made printable and cut);
 * [Failed] is a send that did not take: nothing was sent, or the sign-in ended; [NotKnown] is a send whose answer did not come or did not read: the change may have been signed, and what the node
 * holds is to be read again.
 */
sealed interface HeldApprovalResult {
    data class Signed(val version: Long) : HeldApprovalResult
    data class Refused(val status: Int, val reason: String) : HeldApprovalResult
    data class Failed(val reason: Failure) : HeldApprovalResult
    data object NotKnown : HeldApprovalResult
}
