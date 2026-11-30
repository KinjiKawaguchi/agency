package org.example.protocolprobe

import uniffi.agency_client_protocol.ProtocolException
import uniffi.agency_client_protocol.prepareEnvelope

data class EnvelopeCase(
    val body: String,
    val signer: String,
    val key: String,
    val signature: String,
    val completed: String,
)

fun checkEnvelopes() {
    check(envelopes.isNotEmpty())
    envelopes.forEach { expected ->
        prepareEnvelope(expected.body, expected.signer, expected.key).use { prepared ->
            val bytes = "agency/v1/envelope\n${expected.body}".encodeToByteArray()
            check(prepared.signingText().contentEquals(bytes)) { "Signing text changed" }
            check(prepared.completed(expected.signature) == expected.completed) { "Signed document changed" }
            val returned = prepared.signingText()
            returned.fill(0)
            check(prepared.signingText().contentEquals(bytes)) { "Prepared body was mutable" }
            val failure = runCatching { prepared.completed(otherKindSignature) }.exceptionOrNull()
            check(failure is ProtocolException.InvalidSignature) { "Signature for another kind was accepted" }
        }
    }
}

fun checkInvalidEnvelopes() {
    val expected = envelopes.first()
    val invalid = listOf(
        "{\"unknown\":true,${expected.body.drop(1)}",
        "{\"org\":\"other\",${expected.body.drop(1)}",
        expected.body.replace("\"payload\":{", "\"payload\":{\"text\":\"hidden\","),
        expected.body.replace("r-20260101-000000-abcd", "../request"),
        " ".repeat(65_537) + expected.body,
    )
    invalid.forEach { body ->
        val failure = runCatching {
            prepareEnvelope(body, expected.signer, expected.key).use { }
        }.exceptionOrNull()
        check(failure is ProtocolException.InvalidEnvelope) { "Invalid signed body was accepted" }
    }
}
