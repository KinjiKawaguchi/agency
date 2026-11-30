package org.example.protocolprobe

fun runProbe(): String {
    checkPublicKeys()
    checkInvalidKeys()
    checkEnvelopes()
    checkInvalidEnvelopes()
    return "PROTOCOL_PROBE_FFI_PASS accepted=${validKeys.size} rejected=${invalidKeys.size} envelopes=${envelopes.size}"
}
