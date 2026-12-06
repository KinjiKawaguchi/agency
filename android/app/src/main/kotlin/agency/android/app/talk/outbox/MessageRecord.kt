package agency.android.app.talk.outbox

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.SignedMessageSubmission
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*
import uniffi.agency_client_protocol.prepareMessage

internal val messageStoreJson = Json { encodeDefaults = true }

@Serializable
internal data class MessageRecord(val version: Int, val home: String, val account: String,
    val generation: String, val revision: String, val entries: List<KeptMessage>) {
    fun checked(scope: KeyScope, expectedGeneration: String): MessageRecord {
        require(version == 1 && home == scope.origin && account == scope.account)
        require(generation == expectedGeneration && isMessageRevision(generation) && isMessageRevision(revision))
        require(entries.size <= 50)
        val ids = entries.map { it.checkedMessageId(scope) }
        require(ids.distinct().size == ids.size)
        return this
    }

    fun snapshot(scope: KeyScope) = MessageSnapshot(scope, entries, generation, revision)
}

/** Reuse the native verifier; no copied Kotlin signature rules and no re-signing on restore. */
private fun KeptMessage.checkedMessageId(scope: KeyScope): String {
    require(publicKey.startsWith("p256:") && publicKey.length <= 128)
    SignedMessageSubmission(document)
    require(agentLabel.length <= 4096 && attempts >= 0)
    require(nextAtEpochMillis == null || nextAtEpochMillis >= 0)
    require(status == null || status in 100..599)
    val signed = messageStoreJson.parseToJsonElement(document).jsonObject
    val body = signed.getValue("body").jsonObject
    require(body.string("account") == scope.account)
    prepareMessage(body.toString(), signed.string("signer"), publicKey).use {
        require(it.completed(signed.string("signature")) == document)
    }
    return body.string("id")
}

private fun JsonObject.string(key: String): String = getValue(key).jsonPrimitive.let {
    require(it.isString)
    it.content
}
