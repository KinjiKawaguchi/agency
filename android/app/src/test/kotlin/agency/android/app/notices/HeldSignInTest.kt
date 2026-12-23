package agency.android.app.notices

import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.admission.credentials.KeptCredential
import agency.android.client.node.NodeAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Test

/** The sign-in the always-connected mode holds: what the kept one last opened as, given only while the phone is locked. */
class HeldSignInTest {
    private val address = NodeAddress.parse("https://node.example")
    private val other = NodeAddress.parse("https://other.example")
    private val credential = KeptCredential(address, "alice", "token-1")

    /** The kept sign-in: it opens only while the phone is unlocked, as the device's key lets it. */
    private class Kept(var credential: KeptCredential?) : CredentialStore {
        var isLocked = false
        var isBroken = false
        var writes = 0
        var removals = 0
        override fun read(address: NodeAddress): KeptCredential? {
            val kept = credential ?: return null
            if (isLocked || isBroken) throw CredentialUnavailable()
            return kept
        }
        override fun write(credential: KeptCredential) { writes++ }
        override fun remove(address: NodeAddress) { removals++ }
    }

    private val kept = Kept(credential)
    private val held = HeldSignIn(kept) { kept.isLocked }

    private fun refusedWhenLocked(where: NodeAddress = address) {
        kept.isLocked = true
        assertThrows(CredentialUnavailable::class.java) { held.read(where) }
    }

    @Test fun whileLockedItGivesWhatTheKeptOneOpenedAsBefore() {
        assertSame(credential, held.read(address))
        kept.isLocked = true
        assertSame(credential, held.read(address))
        assertEquals("nothing is written or removed", 0, kept.writes + kept.removals)
    }

    @Test fun aLockedPhoneThatHeldNoneHasNone() = refusedWhenLocked()

    @Test fun itIsNotGivenForAnotherHome() {
        held.read(address)
        refusedWhenLocked(other)
    }

    @Test fun aKeptSignInThatIsGoneIsForgotten() {
        held.read(address)
        kept.credential = null
        assertNull(held.read(address))
        kept.credential = credential
        refusedWhenLocked()
    }

    @Test fun aKeptSignInThatDoesNotOpenOnAnUnlockedPhoneIsNotCoveredByTheHeldOne() {
        held.read(address)
        kept.isBroken = true
        assertThrows(CredentialUnavailable::class.java) { held.read(address) }
        kept.isBroken = false
        refusedWhenLocked()
    }

    @Test fun forgottenItIsHeldAgainOnlyFromAnUnlockedRead() {
        held.read(address)
        held.forget()
        refusedWhenLocked()
        kept.isLocked = false
        held.read(address)
        kept.isLocked = true
        assertSame(credential, held.read(address))
    }

    @Test fun endedItHoldsNothingEvenAfterAnotherRead() {
        held.read(address)
        held.end()
        refusedWhenLocked()
        kept.isLocked = false
        assertSame(credential, held.read(address))
        refusedWhenLocked()
    }
}
