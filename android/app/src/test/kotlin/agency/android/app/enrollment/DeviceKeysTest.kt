package agency.android.app.enrollment

import agency.android.client.pairing.PairingIdentity
import java.security.KeyPairGenerator
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import org.junit.Assert.*
import org.junit.Test

class DeviceKeysTest {
    private val scope = KeyScope("http://127.0.0.1:4700", "alice")
    private val journal = MemoryJournal()
    private val hardware = MemoryHardware()
    private val keys = ScopedDeviceKeys(journal, hardware) { PairingIdentity(it, "d-public", "public-code") }

    @Test fun readDoesNotGenerateAndEnrollmentReusesTheSameIdentity() {
        assertNull(keys.existing(scope))
        assertEquals(0, hardware.creations)
        val first = keys.enroll(scope)
        assertEquals(first, keys.existing(scope))
        assertEquals(first, keys.enroll(scope))
        assertEquals(1, hardware.creations)
        assertEquals(first.publicKey, journal.read(scope.alias))
    }

    @Test fun changedNodeOrAccountGetsAnIndependentAlias() {
        val scopes = listOf(scope, scope.copy(origin = "http://127.0.0.1:4701"), scope.copy(account = "bob"))
        assertEquals(3, scopes.map { it.alias }.toSet().size)
        scopes.forEach { keys.enroll(it) }
        assertEquals(3, hardware.creations)
        assertThrows(IllegalArgumentException::class.java) { scope.copy(account = "alice\nbob") }
    }

    @Test fun lostChangedOrUntrackedKeyNeverGetsReplaced() {
        keys.enroll(scope)
        hardware.values = emptyMap()
        assertThrows(KeyUnavailable::class.java) { keys.enroll(scope) }
        hardware.values = mapOf(scope.alias to "changed")
        assertThrows(KeyUnavailable::class.java) { keys.enroll(scope) }
        journal.values = emptyMap()
        assertThrows(KeyUnavailable::class.java) { keys.enroll(scope) }
        assertEquals(1, hardware.creations)
    }

    @Test fun reservationSurvivesInterruptedCreationAndCannotBeRetriedSilently() {
        hardware.failCreate = true
        assertThrows(KeyUnavailable::class.java) { keys.enroll(scope) }
        assertEquals("", journal.read(scope.alias))
        hardware.failCreate = false
        assertThrows(KeyUnavailable::class.java) { keys.enroll(scope) }
        assertEquals(1, hardware.creations)
    }

    @Test fun journalFailurePreventsKeyCreationAndUntrustedKeyCannotProduceAnIdentity() {
        journal.fail = true
        assertThrows(KeyUnavailable::class.java) { keys.enroll(scope) }
        assertEquals(0, hardware.creations)
        journal.fail = false
        hardware.trusted = false
        assertThrows(KeyUnavailable::class.java) { keys.enroll(scope) }
        assertEquals("", journal.read(scope.alias))
    }

    @Test fun encodesThePlatformPointAndRejectsOtherCurves() {
        val generator = KeyPairGenerator.getInstance("EC")
        generator.initialize(ECGenParameterSpec("secp256r1"))
        val key = generator.generateKeyPair().public as ECPublicKey
        val encoded = encodedPoint(key)
        assertTrue(encoded.startsWith("p256:"))
        val point = Base64.getDecoder().decode(encoded.removePrefix("p256:"))
        assertEquals(65, point.size)
        assertEquals(4, point[0].toInt())
        assertEquals(key.w.affineX, java.math.BigInteger(1, point.copyOfRange(1, 33)))
        assertEquals(key.w.affineY, java.math.BigInteger(1, point.copyOfRange(33, 65)))
        generator.initialize(ECGenParameterSpec("secp384r1"))
        assertThrows(KeyUnavailable::class.java) { encodedPoint(generator.generateKeyPair().public as ECPublicKey) }
    }
}

private class MemoryJournal : KeyJournal {
    var values: Map<String, String> = emptyMap()
    var fail = false
    override fun read(alias: String) = values[alias]
    override fun write(alias: String, publicKey: String) {
        if (fail) throw KeyUnavailable()
        values = values + (alias to publicKey)
    }
}

private class MemoryHardware : HardwareKeys {
    var values: Map<String, String> = emptyMap()
    var creations = 0
    var failCreate = false
    var trusted = true
    override fun contains(alias: String) = alias in values
    override fun create(alias: String) {
        creations++
        if (failCreate) throw KeyUnavailable()
        values = values + (alias to "public-$creations")
    }
    override fun checkedPublicKey(alias: String): String {
        if (!trusted) throw KeyUnavailable()
        return values.getValue(alias)
    }
}
