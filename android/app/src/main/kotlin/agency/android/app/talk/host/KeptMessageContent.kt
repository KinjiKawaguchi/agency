package agency.android.app.talk.host

import agency.android.app.talk.outbox.KeptMessage
import agency.android.client.talk.ConversationKey
import kotlinx.serialization.json.*

/** Only read documents already verified by the signer or the persisted-message boundary. */
internal class KeptMessageContent(val id: String, val key: ConversationKey, val text: String,
    val at: String, val signer: String) {
    override fun toString(): String = "KeptMessageContent"
}
internal fun KeptMessage.content(): KeptMessageContent {
    val signed = Json.parseToJsonElement(document).jsonObject
    val body = signed.getValue("body").jsonObject
    fun value(key: String) = body.getValue(key).jsonPrimitive.content
    return KeptMessageContent(value("id"), ConversationKey(value("org"), value("team"), value("to")),
        value("text"), value("at"), signed.getValue("signer").jsonPrimitive.content)
}
