package agency.android.app.held

import agency.android.app.signing.DecisionKeys
import agency.android.app.signing.SigningContext
import agency.android.app.signing.SigningOperation
import java.security.Signature
import kotlinx.coroutines.CancellationException
import uniffi.agency_client_protocol.PreparedHeldApproval
import uniffi.agency_client_protocol.completeHeldApproval
import uniffi.agency_client_protocol.heldApprovalSigningText
import uniffi.agency_client_protocol.prepareHeldApproval
import uniffi.agency_client_protocol.readHeldTerms

/**
 * The approval of one held change, frozen before the prompt. [terms] is the node's answer as it came, which the signing library reads: the confirmation drawn from it and the digest made from it are
 * of one reading. [at] and [ends] are the times the host chose, [once] the 32 hex characters it drew, [orgName] the org as the person knows it and [sentence] the change as the confirmation said it.
 */
internal data class HeldApprovalToSign(
    val context: SigningContext, val terms: String, val at: String, val ends: String, val once: String,
    val orgName: String, val sentence: String,
) {
    override fun toString(): String = "HeldApprovalToSign"
}

/** What the system's prompt shows: the org by its name and the change as the confirmation said it. Signed nowhere. */
internal data class HeldApprovalConfirmation(val org: String, val sentence: String) {
    override fun toString(): String = "HeldApprovalConfirmation"
}

internal fun interface HeldApprovalAuthentication {
    suspend fun authenticate(signature: Signature, confirmation: HeldApprovalConfirmation): Signature?
}

/**
 * Builds the signed approval of one held change through the signing library, which is the only place the signed bytes are made. The terms must be of the org of the signing context and of the
 * account that owns it; the device that signs is the one the context names. Returns the signed document, which the host sends once and never again by itself.
 */
internal class HeldApprovalSigner(
    private val keys: DecisionKeys, private val authentication: HeldApprovalAuthentication, private val current: () -> SigningContext?,
) {
    suspend fun sign(approval: HeldApprovalToSign): String = try {
        prepare(approval).use { prepared ->
            val confirmation = HeldApprovalConfirmation(approval.orgName, approval.sentence)
            SigningOperation(keys, current).complete(approval.context, heldApprovalSigningText(prepared),
                { authentication.authenticate(it, confirmation) }, { signature -> completeHeldApproval(prepared, signature) })
        }
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (cancelled: HeldApprovalCancelled) { throw cancelled }
    catch (_: Exception) { throw HeldApprovalUnavailable() }
    catch (_: LinkageError) { throw HeldApprovalUnavailable() }

    private fun prepare(approval: HeldApprovalToSign): PreparedHeldApproval {
        val context = approval.context
        val terms = readHeldTerms(approval.terms)
        require(terms.org == context.org)
        require(terms.account == context.scope.account)
        return prepareHeldApproval(approval.terms, context.deviceId, context.publicKey, approval.at, approval.ends, approval.once)
    }
}

/** Do not expose platform exceptions, key aliases or signed text to logs or the screen. */
internal open class HeldApprovalUnavailable : Exception("The change could not be approved. Nothing was sent.")

internal class HeldApprovalCancelled : HeldApprovalUnavailable()
