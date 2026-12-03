package org.example.protocolprobe

import uniffi.agency_client_protocol.ProtocolException
import uniffi.agency_client_protocol.prepareMessage

data class MessageCase(
    val body: String,
    val signer: String,
    val key: String,
    val signature: String,
    val completed: String,
)

fun checkMessages() {
    check(messages.size == 3)
    messages.forEach { expected ->
        prepareMessage(expected.body, expected.signer, expected.key).use { prepared ->
            val bytes = "agency/v1/message\n${expected.body}".encodeToByteArray()
            check(prepared.signingText().contentEquals(bytes)) { "Message signing text changed" }
            check(prepared.completed(expected.signature) == expected.completed) { "Signed message changed" }
            val returned = prepared.signingText()
            returned.fill(0)
            check(prepared.signingText().contentEquals(bytes)) { "Prepared message was mutable" }
            val failure = runCatching { prepared.completed(envelopeSignature) }.exceptionOrNull()
            check(failure is ProtocolException.InvalidSignature) { "Envelope signature accepted for message" }
        }
    }
}

fun checkInvalidMessages() {
    val expected = messages.first()
    val invalid = listOf(
        "{\"unknown\":true,${expected.body.drop(1)}",
        "{\"to\":\"other\",${expected.body.drop(1)}",
        "{\"inReplyTo\":null,\"inReplyTo\":null,${expected.body.drop(1)}",
        expected.body.replace("\"org\":\"acme\"", "\"org\":\"INVALID\""),
        " ".repeat(65_537) + expected.body,
    )
    invalid.forEach { body ->
        check(body != expected.body)
        val failure = runCatching {
            prepareMessage(body, expected.signer, expected.key).use { }
        }.exceptionOrNull()
        check(failure is ProtocolException.InvalidMessage) { "Invalid message body was accepted" }
    }
}
