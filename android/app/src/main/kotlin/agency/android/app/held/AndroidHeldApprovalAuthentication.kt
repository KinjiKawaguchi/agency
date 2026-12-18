package agency.android.app.held

import agency.android.app.R
import agency.android.app.signing.AuthenticationUnavailable
import agency.android.app.signing.AuthenticationWords
import agency.android.app.signing.BiometricAuthentication
import android.content.Context
import java.security.Signature

/**
 * The prompt of the system (fingerprint or face) for one approval of a held change: its title says what is asked, its subtitle names the org, and its description is the change as the confirmation
 * said it. A person who cancels it ends the approval there: [HeldApprovalCancelled], which is not a failure of the key, so that the screen says nothing was sent.
 */
internal class AndroidHeldApprovalAuthentication(private val context: Context) : HeldApprovalAuthentication {
    override suspend fun authenticate(signature: Signature, confirmation: HeldApprovalConfirmation): Signature? = try {
        BiometricAuthentication(context).authenticate(signature, AuthenticationWords(
            context.getString(R.string.held_approval_title), confirmation.org, confirmation.sentence, context.getString(R.string.held_approval_cancel),
        ))
    } catch (failure: AuthenticationUnavailable) {
        throw if (failure.cancelled) HeldApprovalCancelled() else HeldApprovalUnavailable()
    }
}
