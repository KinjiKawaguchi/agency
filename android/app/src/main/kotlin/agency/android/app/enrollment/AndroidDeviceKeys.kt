package agency.android.app.enrollment

import agency.android.client.pairing.PairingIdentity
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyInfo
import android.security.keystore.KeyProperties
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.security.spec.ECParameterSpec
import java.util.Base64
import uniffi.agency_client_protocol.publicKeyDetails

internal fun androidDeviceKeys(context: Context): DeviceKeys = ScopedDeviceKeys(
    PublicKeyJournal(context), AndroidHardwareKeys(),
) { encoded ->
    try {
        val details = publicKeyDetails(encoded)
        if (details.isEd25519) throw KeyUnavailable()
        PairingIdentity(details.publicKey, details.deviceId, details.pairingCode)
    } catch (_: Exception) { throw KeyUnavailable() }
    catch (_: LinkageError) { throw KeyUnavailable() }
}

internal class PublicKeyJournal(context: Context) : KeyJournal {
    private val preferences = context.getSharedPreferences("device-public-keys", Context.MODE_PRIVATE)
    override fun read(alias: String): String? = guarded { preferences.getString(alias, null) }
    override fun write(alias: String, publicKey: String) = guarded {
        if (!preferences.edit().putString(alias, publicKey).commit()) throw KeyUnavailable()
    }
}

internal class AndroidHardwareKeys : HardwareKeys {
    private fun store(): KeyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    override fun contains(alias: String): Boolean = guarded { store().containsAlias(alias) }

    override fun create(alias: String) = guarded {
        if (contains(alias)) throw KeyUnavailable()
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setUserAuthenticationRequired(true)
            .setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
            .setInvalidatedByBiometricEnrollment(true)
            .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore").apply {
            initialize(spec)
        }.generateKeyPair()
        Unit
    }

    override fun checkedPublicKey(alias: String): String = checkedEntry(alias).publicKey

    fun checkedEntry(alias: String): CheckedDeviceKey = guarded {
        val store = store()
        val privateKey = store.getKey(alias, null) as? PrivateKey ?: throw KeyUnavailable()
        if (privateKey.algorithm != KeyProperties.KEY_ALGORITHM_EC) throw KeyUnavailable()
        val info = KeyFactory.getInstance(privateKey.algorithm, "AndroidKeyStore").getKeySpec(privateKey, KeyInfo::class.java)
        KeyPolicy(info.securityLevel, info.origin, info.keySize, info.purposes, info.digests.toSet(),
            info.isUserAuthenticationRequired, info.userAuthenticationValidityDurationSeconds,
            info.userAuthenticationType, info.isUserAuthenticationRequirementEnforcedBySecureHardware,
            info.isUserAuthenticationValidWhileOnBody, info.isInvalidatedByBiometricEnrollment).requireHardware()
        val publicKey = store.getCertificate(alias)?.publicKey as? ECPublicKey ?: throw KeyUnavailable()
        CheckedDeviceKey(privateKey, encodedPoint(publicKey))
    }
}

internal data class CheckedDeviceKey(val privateKey: PrivateKey, val publicKey: String)

/** SEC1 representation of the platform P-256 point; Rust validates it and derives the identity. */
internal fun encodedPoint(key: ECPublicKey): String {
    val expected = AlgorithmParameters.getInstance("EC").apply { init(ECGenParameterSpec("secp256r1")) }
        .getParameterSpec(ECParameterSpec::class.java)
    if (key.params.curve != expected.curve || key.params.generator != expected.generator ||
        key.params.order != expected.order || key.params.cofactor != expected.cofactor) throw KeyUnavailable()
    fun coordinate(value: java.math.BigInteger): ByteArray {
        if (value.signum() < 0 || value.bitLength() > 256) throw KeyUnavailable()
        val bytes = value.toByteArray().takeLast(32).toByteArray()
        return ByteArray(32 - bytes.size) + bytes
    }
    return "p256:" + Base64.getEncoder().encodeToString(byteArrayOf(4) + coordinate(key.w.affineX) + coordinate(key.w.affineY))
}

private inline fun <T> guarded(block: () -> T): T = try { block() }
catch (_: Exception) { throw KeyUnavailable() }
