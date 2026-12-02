package agency.android.app.admission.credentials

import agency.android.client.node.NodeAddress
import java.io.File
import java.nio.channels.FileChannel
import java.nio.file.StandardOpenOption
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class CredentialStoreTest {
    @get:Rule val temporary = TemporaryFolder()
    private val address = NodeAddress.parse("https://example.test")
    private val other = NodeAddress.parse("https://other.example.test")
    private val credential = KeptCredential(address, "alice", "fixture.token.for.tests")
    private val keys = TestCredentialKeys()
    private val directory get() = File(temporary.root, "admission")
    private fun store() = FileCredentialStore(directory, keys, syncDirectory = ::sync)

    @Test fun encryptedRoundTripContainsNeitherTheTokenNorTheAccount() {
        val store = store()
        assertNull(store.read(address))
        assertEquals(0, keys.created)
        store.write(credential)
        val first = directory.listFiles()!!.single().readBytes()
        val restored = store().read(address)!!
        assertEquals(credential.token, restored.token)
        assertEquals("alice", restored.account)
        assertEquals(address.origin, restored.address.origin)
        assertFalse(first.toString(Charsets.ISO_8859_1).contains(credential.token))
        assertFalse(first.toString(Charsets.ISO_8859_1).contains("alice"))
        assertFalse(restored.toString().contains(credential.token))
        store.write(credential)
        assertFalse(first.contentEquals(directory.listFiles()!!.single().readBytes()))
        assertEquals(1, keys.created)
        assertNull(store.read(other))
    }

    @Test fun tamperingTruncationAndUnsupportedVersionsAreRefused() {
        val store = store()
        store.write(credential)
        val file = directory.listFiles()!!.single()
        val original = file.readBytes()
        val variants = listOf(original.copyOf().also { it[it.lastIndex] = (it.last().toInt() xor 1).toByte() },
            original.copyOf().also { it[0] = 2 }, original.copyOf(20), ByteArray(65537))
        for (bytes in variants) {
            file.writeBytes(bytes)
            val failure = assertThrows(CredentialUnavailable::class.java) { store.read(address) }
            assertNull(failure.cause)
            assertFalse(failure.toString().contains(credential.token))
        }
    }

    @Test fun anotherHomeCannotReadTheSameCiphertextEvenWithTheSameKey() {
        val store = store()
        store.write(credential)
        val original = directory.listFiles()!!.single()
        val originalKey = keys.values.values.single()
        store.write(KeptCredential(other, "bob", "other.fixture"))
        val destination = directory.listFiles()!!.single { it != original }
        val otherAlias = keys.values.keys.single { keys.values[it] !== originalKey }
        keys.values = keys.values + (otherAlias to originalKey)
        destination.writeBytes(original.readBytes())
        assertThrows(CredentialUnavailable::class.java) { store.read(other) }
    }

    @Test fun aLostKeyIsNeverRegeneratedForExistingCiphertext() {
        val store = store()
        store.write(credential)
        keys.values = emptyMap()
        assertThrows(CredentialUnavailable::class.java) { store.read(address) }
        assertThrows(CredentialUnavailable::class.java) { store.write(credential) }
        assertEquals(1, keys.created)
        store.remove(address)
        store.write(credential)
        assertEquals(2, keys.created)
    }

    @Test fun disconnectRemovesBothCiphertextAndItsKeyButPreservesAnotherHome() {
        val store = store()
        store.write(credential)
        store.write(KeptCredential(other, "bob", "other.fixture"))
        store.remove(address)
        assertNull(store.read(address))
        assertEquals(1, directory.listFiles()!!.size)
        assertEquals(1, keys.values.size)
        assertEquals("bob", store.read(other)!!.account)
        store.remove(address)
        assertEquals(1, keys.values.size)
    }

    @Test fun fileSyncFailureCannotReportACredentialKept() {
        val store = FileCredentialStore(directory, keys, { error("fixture private failure") }, ::sync)
        val failure = assertThrows(CredentialUnavailable::class.java) { store.write(credential) }
        assertNull(failure.cause)
        assertTrue(directory.listFiles()!!.isEmpty())
    }

    @Test fun failedKeyRemovalStillRemovesTheFileAndReportsFailure() {
        val store = store()
        store.write(credential)
        keys.refuseRemoval = true
        assertThrows(CredentialUnavailable::class.java) { store.remove(address) }
        assertTrue(directory.listFiles()!!.isEmpty())
    }

    @Test fun invalidInputsCannotBeKept() {
        for (token in listOf("", "a\nb", "a b", "é", "a".repeat(16385))) {
            assertThrows(IllegalArgumentException::class.java) { KeptCredential(address, "alice", token) }
        }
        assertThrows(IllegalArgumentException::class.java) { KeptCredential(address, "../alice", "fixture") }
        assertThrows(IllegalArgumentException::class.java) {
            KeptCredential(NodeAddress.parse("http://127.0.0.1:4700"), "alice", "fixture")
        }
    }
}

internal class TestCredentialKeys : CredentialKeys {
    var values: Map<String, SecretKey> = emptyMap()
    var created = 0
    var refuseRemoval = false
    override fun existing(alias: String) = values[alias]
    override fun create(alias: String): SecretKey {
        created++
        return KeyGenerator.getInstance("AES").apply { init(256) }.generateKey().also { values = values + (alias to it) }
    }
    override fun remove(alias: String) {
        check(!refuseRemoval)
        values = values - alias
    }
}

private fun sync(directory: File) = FileChannel.open(directory.toPath(), StandardOpenOption.READ).use { it.force(true) }
