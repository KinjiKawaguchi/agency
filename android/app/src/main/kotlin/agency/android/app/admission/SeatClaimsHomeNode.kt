package agency.android.app.admission

import agency.android.client.node.NodeFailure
import agency.android.client.organization.claims.*

/** Optional claim calls of the home node, supplied by an admitted node adapter: none of them throws for a node that could not be asked. */
internal interface SeatClaimsHomeNode {
    val seatClaims: SeatClaims
}

/** The claim calls of a client, built when one is made: building it reads the account, and a failure of that read is the call's. */
internal class ClientSeatClaims(private val open: () -> SeatClaims) : SeatClaims {
    override fun waiting(): ClaimsRead = try { open().waiting() } catch (failure: NodeFailure) { ClaimsRead.Failed(failure.reason) }

    override fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink> = write { it.makeLink(org, seat, email) }

    override fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation> = write { it.confirm(claim, pairingCode) }

    override fun reject(claim: String): ClaimWrite<Unit> = write { it.reject(claim) }

    private fun <T> write(call: (SeatClaims) -> ClaimWrite<T>): ClaimWrite<T> =
        try { call(open()) } catch (failure: NodeFailure) { ClaimWrite.Failed(failure.reason) }
}
