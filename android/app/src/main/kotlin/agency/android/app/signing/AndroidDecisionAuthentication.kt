package agency.android.app.signing

import agency.android.inbox.InboxWords
import android.content.Context
import java.security.Signature

internal class AndroidDecisionAuthentication(
    private val context: Context,
    private val words: InboxWords = InboxWords.forLanguage(context.resources.configuration.locales[0].language),
) : DecisionAuthentication {
    override suspend fun authenticate(signature: Signature, confirmation: SigningConfirmation): Signature? = try {
        val description = listOfNotNull(
            confirmation.choice?.let { words.text("confirm.chose", "choice" to it) } ?: words.text("confirm.commentOnly"),
            confirmation.comment.takeIf(String::isNotEmpty)?.let { words.text("confirm.note", "text" to it) },
        ).joinToString("\n\n")
        BiometricAuthentication(context).authenticate(signature,
            AuthenticationWords(words.text("confirm.title"), confirmation.title, description, words.text("confirm.cancel")))
    } catch (failure: AuthenticationUnavailable) {
        throw if (failure.cancelled) DecisionSigningCancelled() else DecisionSigningUnavailable()
    }
}
