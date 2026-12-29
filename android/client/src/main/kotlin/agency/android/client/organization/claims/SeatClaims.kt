package agency.android.client.organization.claims

import agency.android.client.node.Failure
import java.time.Instant

/** A person who opened a seat's claim link and waits for the owner: what the owner compares with that person's screen. */
data class WaitingClaim(
    val id: String, val org: String, val seat: String, val seatLabel: String, val deviceLabel: String, val pairingCode: String,
    val redeemedAt: Instant, val screenPrompt: ScreenPrompt? = null,
)

/** The node's own prompt for a claim's held confirmation: [UP] while it is on the node's screen, [READY] when a confirm would raise it. */
enum class ScreenPrompt { UP, READY }

/** A claim link just made. It holds the secret code, which the node answers this once; [isLocalOnly] says it opens on the node's machine only. */
data class ClaimLink(val link: String, val isLocalOnly: Boolean) {
    /** The link is a secret: it is in no log or crash report. */
    override fun toString(): String = "ClaimLink(isLocalOnly=$isLocalOnly)"
}

/** What a confirmation came to: [SIGNED] made the seat a member; [HELD] waits for the root key's signature. */
enum class Confirmation { SIGNED, HELD }

sealed interface ClaimsRead {
    data class Ready(val claims: List<WaitingClaim>) : ClaimsRead
    /** The viewer is not the owner, or the node has no such list: nothing waits here to be shown. */
    data object None : ClaimsRead
    data class Failed(val reason: Failure) : ClaimsRead
}

/** What a write about a claim came to. [NotKnown] is a send whose answer did not come or did not read: what the node holds is to be read again. */
sealed interface ClaimWrite<out T> {
    data class Done<T>(val value: T) : ClaimWrite<T>
    /** The node's refusal: its status and, when it gives one, its code. */
    data class Refused(val status: Int, val code: String?) : ClaimWrite<Nothing>
    data class Failed(val reason: Failure) : ClaimWrite<Nothing>
    data object NotKnown : ClaimWrite<Nothing>
}

/** The owner's side of a seat's claim (`docs/protocol.md`, "Claim link"): the link made, and the people who wait confirmed or refused. */
interface SeatClaims {
    fun waiting(): ClaimsRead

    fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink>

    /** [pairingCode] is the one the owner was shown and compared with the person's screen. */
    fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation>

    fun reject(claim: String): ClaimWrite<Unit>
}
