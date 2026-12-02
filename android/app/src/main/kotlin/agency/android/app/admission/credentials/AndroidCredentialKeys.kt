package agency.android.app.admission.credentials

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyStore
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/** These keys protect admission credentials; they never sign decisions or impersonate device keys. */
internal class AndroidCredentialKeys : CredentialKeys {
    private fun store() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    override fun existing(alias: String): SecretKey? = credentialGuard {
        val store = store()
        if (!store.containsAlias(alias)) null
        else checkNotNull(store.getKey(alias, null) as? SecretKey)
    }

    override fun create(alias: String): SecretKey = credentialGuard {
        require(!store().containsAlias(alias))
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(credentialKeySpec(alias))
            generateKey()
        }
    }

    override fun remove(alias: String) = credentialGuard {
        val store = store()
        store.deleteEntry(alias)
        require(!store.containsAlias(alias))
    }
}

internal fun credentialKeySpec(alias: String) = KeyGenParameterSpec.Builder(alias,
    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
    .setKeySize(256)
    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
    .setRandomizedEncryptionRequired(true)
    .setUnlockedDeviceRequired(true)
    .build()
