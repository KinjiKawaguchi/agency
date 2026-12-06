package agency.android.app.talk.signing

import agency.android.app.signing.SigningFixture
import agency.android.client.talk.ConversationKey
import agency.android.talk.composer.MessageScope
import agency.android.talk.composer.MessageSubmission
import java.security.Signature

internal class MessageSigningFixture {
    val signing = SigningFixture()
    val scope = MessageScope(signing.context.scope.origin, signing.context.scope.account,
        ConversationKey("acme", "app", "worker-7"))
    val message = MessageToSign(signing.context,
        MessageSubmission("editor", scope, 1, 3, "Research agent", "One\n\t二 😀"),
        "ab".repeat(16), "2026-12-04T00:00:00Z")
    fun signer(authentication: suspend (Signature, MessageConfirmation) -> Signature? = { signature, _ -> signature }) =
        MessageSigner(signing.keys, MessageAuthentication(authentication)) { signing.current }
}
