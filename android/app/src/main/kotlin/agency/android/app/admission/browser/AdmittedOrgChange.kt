package agency.android.app.admission.browser

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.changes.OrgChangeWrite

/**
 * An org change sent under the admission it was asked under. It is checked against the admission before it is sent (a failure then is a failure: nothing was sent); after it, a replaced
 * delegate or a disconnect makes it [OrgChangeWrite.NotKnown], since it may have been taken. A request the node did not take because the sign-in ended ends the admission.
 */
internal fun OrganizationReadBoundary.admittedChange(call: () -> OrgChangeWrite): OrgChangeWrite {
    try { read { } } catch (failure: NodeFailure) { return OrgChangeWrite.Failed(failure.reason) }
    var sent: OrgChangeWrite? = null
    return try {
        read {
            call().also {
                sent = it
                if (it is OrgChangeWrite.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (_: NodeFailure) {
        sent?.takeIf { it is OrgChangeWrite.Failed && it.reason == Failure.NOT_ADMITTED } ?: OrgChangeWrite.NotKnown
    }
}
