package agency.android.app.talk.signing

import agency.android.app.signing.AuthenticationUnavailable
import agency.android.app.signing.AuthenticationWords
import agency.android.app.signing.BiometricAuthentication
import agency.android.inbox.InboxWords
import agency.android.talk.TalkWords
import android.content.Context
import java.security.Signature

internal class AndroidMessageAuthentication(private val context: Context, private val words: TalkWords,
    private val inbox: InboxWords) : MessageAuthentication {
    override suspend fun authenticate(signature: Signature, confirmation: MessageConfirmation): Signature? = try {
        BiometricAuthentication(context).authenticate(signature, AuthenticationWords(
            words.text("composer.field", "label" to confirmation.recipient), "${confirmation.org} / ${confirmation.team}",
            confirmation.text, inbox.text("confirm.cancel")))
    } catch (failure: AuthenticationUnavailable) {
        throw if (failure.cancelled) MessageSigningCancelled() else MessageSigningUnavailable()
    }
}
