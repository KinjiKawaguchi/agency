package org.example.protocolprobe

fun runProbe(): String {
    checkPublicKeys()
    checkInvalidKeys()
    checkEnvelopes()
    checkInvalidEnvelopes()
    checkMessages()
    checkInvalidMessages()
    return "PROTOCOL_PROBE_FFI_PASS accepted=${validKeys.size} rejected=${invalidKeys.size} envelopes=${envelopes.size} messages=${messages.size}"
}
