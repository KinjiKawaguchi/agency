package agency.android.app.signing

import java.security.Signature
import java.util.Base64
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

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
        requireCurrent(decision.context)
        val confirmation = decision.confirmation()
        prepareDecision(decision).use { prepared ->
            val bytes = prepared.signingText()
            val signature = keys.authorize(decision.context)
            val authenticated = authentication.authenticate(signature, confirmation)
            requireCurrent(decision.context)
            keys.check(decision.context)
            require(authenticated === signature)
            signature.update(bytes)
            val raw = derToRaw(signature.sign())
            val completed = prepared.completed(Base64.getEncoder().encodeToString(raw))
            requireCurrent(decision.context)
            keys.check(decision.context)
            completed
        }
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (cancelled: DecisionSigningCancelled) { throw cancelled }
    catch (_: Exception) { throw DecisionSigningUnavailable() }
    catch (_: LinkageError) { throw DecisionSigningUnavailable() }

    private suspend fun requireCurrent(expected: SigningContext) {
        currentCoroutineContext().ensureActive()
        require(current() == expected)
    }
}

/** Do not expose platform exceptions, key aliases or signed text to logs or the screen. */
internal open class DecisionSigningUnavailable : Exception("The decision could not be signed. Nothing was sent.")

internal class DecisionSigningCancelled : DecisionSigningUnavailable()
