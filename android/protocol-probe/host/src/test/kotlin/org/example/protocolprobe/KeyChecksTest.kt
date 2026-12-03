package org.example.protocolprobe

import org.junit.Test

class KeyChecksTest {
    @Test fun knownKeysKeepTheirIdentityAcrossJna() = checkPublicKeys()

    @Test fun malformedAndWeakKeysAreRefusedAcrossJna() = checkInvalidKeys()

    @Test fun preparedEnvelopesMatchSharedSignaturesAcrossJna() = checkEnvelopes()

    @Test fun unsupportedSignedBodiesAreRefusedAcrossJna() = checkInvalidEnvelopes()

    @Test fun preparedMessagesMatchSharedSignaturesAcrossJna() = checkMessages()

    @Test fun malformedMessagesAreRefusedAcrossJna() = checkInvalidMessages()
}
