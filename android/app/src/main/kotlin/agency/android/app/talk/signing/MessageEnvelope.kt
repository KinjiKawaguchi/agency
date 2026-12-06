package agency.android.app.talk.signing

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import uniffi.agency_client_protocol.PreparedMessage
import uniffi.agency_client_protocol.prepareMessage

/** Validate the immutable selection before either displaying or signing it. */
internal fun prepareSubmission(message: MessageToSign): PreparedMessage {
    val submission = message.submission
    val scope = submission.scope
    require(scope.home == message.context.scope.origin && scope.account == message.context.scope.account)
    require(scope.conversation.org == message.context.org)
    val body = buildJsonObject {
        put("id", message.id)
        put("org", scope.conversation.org)
        put("team", scope.conversation.team)
        put("to", scope.conversation.talkWith)
        put("text", submission.text)
        message.inReplyTo?.let { put("inReplyTo", it) }
        put("account", scope.account)
        put("at", message.at)
    }
    return prepareMessage(body.toString(), message.context.deviceId, message.context.publicKey)
}
