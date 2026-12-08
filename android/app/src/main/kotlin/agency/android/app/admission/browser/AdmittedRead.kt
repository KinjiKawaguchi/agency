package agency.android.app.admission.browser

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure

/**
 * One organization read under the boundary, the single place that does it for every read of a unit page: [call] must finish under the
 * admission and delegate that began it; an answer that says the sign-in ended ([reasonOf] gives [Failure.NOT_ADMITTED]) ends the admission as
 * the boundary's own failure does, and any other answer, a refusal included, is the read's own. A failure of the boundary is the read's
 * failure, made by [fail].
 */
internal fun <R> OrganizationReadBoundary.admitted(fail: (Failure) -> R, reasonOf: (R) -> Failure?, call: () -> R): R = try {
    read { call().also { if (reasonOf(it) == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED) } }
} catch (failure: NodeFailure) { fail(failure.reason) }
