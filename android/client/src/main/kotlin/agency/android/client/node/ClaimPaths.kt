package agency.android.client.node

private val CLAIM_LINK_PATH = Regex("/api/orgs/$ID_PATTERN/seats/$ID_PATTERN/claim-link")
private val CLAIM_CONFIRM_PATH = Regex("/api/claims/$ID_PATTERN\\.$ID_PATTERN/confirm")
private val CLAIM_REJECT_PATH = Regex("/api/claims/$ID_PATTERN\\.$ID_PATTERN/reject")

/** The path a seat's claim link is made on, built from ids that are checked as path parts. */
internal fun claimLinkPath(org: String, seat: String): String = "/api/orgs/${pathId(org)}/seats/${pathId(seat)}/claim-link"

internal fun claimConfirmPath(claim: String): String = claimPath(claim, "confirm", CLAIM_CONFIRM_PATH)

internal fun claimRejectPath(claim: String): String = claimPath(claim, "reject", CLAIM_REJECT_PATH)

/** A claim's id is the org's id, a dot and the seat's id: any other text is refused before it is put in a path. */
private fun claimPath(claim: String, last: String, form: Regex): String {
    val path = "/api/claims/$claim/$last"
    requireNode(form.matches(path), Failure.INVALID_INPUT)
    return path
}

/** Whether `path` is exactly a form a claim is written on: a query, an extra segment, an escape or a dot segment make it another path. */
internal fun isClaimLinkPath(path: String): Boolean = CLAIM_LINK_PATH.matches(path)

internal fun isClaimConfirmPath(path: String): Boolean = CLAIM_CONFIRM_PATH.matches(path)

internal fun isClaimRejectPath(path: String): Boolean = CLAIM_REJECT_PATH.matches(path)
