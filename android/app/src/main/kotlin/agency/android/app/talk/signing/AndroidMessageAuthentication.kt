package agency.android.app.talk.signing

import agency.android.inbox.InboxWords
import agency.android.talk.TalkWords
import android.content.Context
import java.security.Signature

@Suppress("UNUSED_PARAMETER")
internal class AndroidMessageAuthentication(context: Context, words: TalkWords, inbox: InboxWords) : MessageAuthentication {
    override suspend fun authenticate(signature: Signature, confirmation: MessageConfirmation): Signature? =
        throw MessageSigningUnavailable()
}
