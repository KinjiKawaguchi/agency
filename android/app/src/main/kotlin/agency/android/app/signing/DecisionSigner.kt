package agency.android.app.signing

import java.security.Signature
import kotlinx.coroutines.CancellationException

internal fun interface DecisionAuthentication {
    suspend fun authenticate(signature: Signature, confirmation: SigningConfirmation): Signature?
}

/** Completes one frozen envelope; the host must persist it before attempting any delivery. */
internal class DecisionSigner(
    private val keys: DecisionKeys,
    private val authentication: DecisionAuthentication,
    private val current: () -> SigningContext?,
) {
    suspend fun sign(decision: DecisionToSign): String = try {
        val confirmation = decision.confirmation()
        prepareDecision(decision).use { prepared ->
            SigningOperation(keys, current).complete(decision.context, prepared.signingText(),
                { authentication.authenticate(it, confirmation) }, prepared::completed)
        }
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (cancelled: DecisionSigningCancelled) { throw cancelled }
    catch (_: Exception) { throw DecisionSigningUnavailable() }
    catch (_: LinkageError) { throw DecisionSigningUnavailable() }
}

/** Do not expose platform exceptions, key aliases or signed text to logs or the screen. */
internal open class DecisionSigningUnavailable : Exception("The decision could not be signed. Nothing was sent.")

internal class DecisionSigningCancelled : DecisionSigningUnavailable()
