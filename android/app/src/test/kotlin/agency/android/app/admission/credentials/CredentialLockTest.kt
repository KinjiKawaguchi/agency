package agency.android.app.admission.credentials

import agency.android.client.node.NodeAddress
import java.io.File
import java.nio.channels.FileChannel
import java.nio.file.StandardOpenOption
import javax.crypto.SecretKey
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Simulated key unavailability exercises storage recovery, not platform lock enforcement. */
class CredentialLockTest {
    @get:Rule val temporary = TemporaryFolder()
    private val address = NodeAddress.parse("https://example.test")
    private val credential = KeptCredential(address, "alice", "fixture.admission")
    private val keys = LockableCredentialKeys()
    private val directory get() = File(temporary.root, "admission")
    private fun store() = FileCredentialStore(directory, keys, syncDirectory = { directory ->
        FileChannel.open(directory.toPath(), StandardOpenOption.READ).use { it.force(true) }
    })

    @Test fun unavailableKeyRefusesReadAndWriteWithoutReplacingTheCredential() {
        val store = store()
        store.write(credential)
        val file = directory.listFiles()!!.single()
        val bytes = file.readBytes()
        val key = keys.backing.values.values.single()
        keys.locked = true
        for (operation in listOf<() -> Unit>({ store.read(address) }, { store.write(credential) })) {
            val failure = assertThrows(CredentialUnavailable::class.java) { operation() }
            assertNull(failure.cause)
            assertArrayEquals(bytes, file.readBytes())
            assertSame(key, keys.backing.values.values.single())
            assertEquals(1, keys.backing.created)
        }
        keys.locked = false
        assertEquals(credential.token, store().read(address)!!.token)
        store.write(KeptCredential(address, "alice", "fixture.refreshed"))
        assertEquals("fixture.refreshed", store().read(address)!!.token)
        assertSame(key, keys.backing.values.values.single())
        assertEquals(1, keys.backing.created)
    }

    @Test fun lockedAdmissionCannotBecomeAnEmptySignInAndUnlockRestoresTheSameAccount() {
        val store = store()
        store.write(credential)
        val lifecycle = CredentialLifecycle(store)
        val oldLease = lifecycle.begin(address)
        keys.locked = true
        assertThrows(CredentialUnavailable::class.java) { lifecycle.saved(oldLease) }
        assertThrows(CredentialUnavailable::class.java) { lifecycle.keep(oldLease, credential) }
        assertThrows(CredentialUnavailable::class.java) { lifecycle.begin(address) }
        assertFalse(lifecycle.isCurrent(oldLease))
        keys.locked = false
        val restored = lifecycle.begin(address)
        assertEquals("alice", restored.account)
        assertEquals(credential.token, lifecycle.saved(restored)!!.token)
        assertEquals(1, keys.backing.created)
    }

    @Test fun disconnectWhileLockedRemovesTheCredentialAndInvalidatesItsLease() {
        val store = store()
        store.write(credential)
        val lifecycle = CredentialLifecycle(store)
        val lease = lifecycle.begin(address)
        keys.locked = true
        lifecycle.forget(address)
        assertFalse(lifecycle.isCurrent(lease))
        assertTrue(directory.listFiles()!!.isEmpty())
        assertTrue(keys.backing.values.isEmpty())
        keys.locked = false
        assertNull(store().read(address))
        assertThrows(CredentialUnavailable::class.java) { lifecycle.keep(lease, credential) }
        assertEquals(1, keys.backing.created)
    }
}

private class LockableCredentialKeys : CredentialKeys {
    val backing = TestCredentialKeys()
    var locked = false
    override fun existing(alias: String): SecretKey? {
        check(!locked) { "fixture unavailable key" }
        return backing.existing(alias)
    }
    override fun create(alias: String): SecretKey {
        check(!locked)
        return backing.create(alias)
    }
    override fun remove(alias: String) = backing.remove(alias)
}
