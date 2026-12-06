package agency.android.app.talk.host

import agency.android.app.talk.outbox.KeptMessage
import agency.android.client.talk.MessageSendResult
import agency.android.talk.composer.MessageReadiness
import agency.android.talk.composer.MessageSubmission

/** Each operation checks the same admitted home/account; signing returns verified, unretained bytes. */
internal interface MessageHostPort {
    suspend fun refresh(): Map<String, MessageReadiness>
    suspend fun sign(submission: MessageSubmission): KeptMessage
    suspend fun authorized(message: KeptMessage): Boolean
    suspend fun send(message: KeptMessage): MessageSendResult
}
