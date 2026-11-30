package org.example.protocolprobe

fun runProbe(): String {
    checkPublicKeys()
    checkInvalidKeys()
    return "PROTOCOL_PROBE_FFI_PASS accepted=${validKeys.size} rejected=${invalidKeys.size}"
}
