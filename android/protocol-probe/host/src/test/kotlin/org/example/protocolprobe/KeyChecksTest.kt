package org.example.protocolprobe

import org.junit.Test

class KeyChecksTest {
    @Test fun knownKeysKeepTheirIdentityAcrossJna() = checkPublicKeys()

    @Test fun malformedAndWeakKeysAreRefusedAcrossJna() = checkInvalidKeys()
}
