package agency.android.client.organization.changes

/**
 * What a request for an org change came to. [Held] is a 202: the change waits for the root key, and is not made; [Changed] a 200 with the version the root key signed at once. [Refused] is the
 * node's refusal (its status and its reason, made printable); [Failed] a request that did not go out or that the node did not take; [NotKnown] one whose answer did not come, or came as one
 * that says neither: it may have been taken.
 */
sealed interface OrgChangeWrite {
    data class Held(val handle: String) : OrgChangeWrite
    data class Changed(val version: Long) : OrgChangeWrite
    data class Refused(val status: Int, val reason: String) : OrgChangeWrite
    data class Failed(val reason: agency.android.client.node.Failure) : OrgChangeWrite
    data object NotKnown : OrgChangeWrite
}
