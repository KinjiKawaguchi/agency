package org.example.protocolprobe

import uniffi.agency_client_protocol.ProtocolException
import uniffi.agency_client_protocol.publicKeyDetails

data class KeyCase(
    val key: String,
    val fingerprint: String,
    val deviceId: String,
    val pairingCode: String,
    val isEd25519: Boolean,
)

fun checkPublicKeys() {
    check(validKeys.isNotEmpty())
    validKeys.forEach { expected ->
        val actual = publicKeyDetails(expected.key)
        check(actual.publicKey == expected.key) { "Public key changed" }
        check(actual.fingerprint == expected.fingerprint) { "Fingerprint changed" }
        check(actual.deviceId == expected.deviceId) { "Device identity changed" }
        check(actual.pairingCode == expected.pairingCode) { "Pairing code changed" }
        check(actual.isEd25519 == expected.isEd25519) { "Key kind changed" }
    }
}

fun checkInvalidKeys() {
    check(invalidKeys.isNotEmpty())
    invalidKeys.forEach { encoded ->
        val failure = runCatching { publicKeyDetails(encoded) }.exceptionOrNull()
        check(failure is ProtocolException.InvalidPublicKey) { "Expected invalid public key error" }
    }
}
