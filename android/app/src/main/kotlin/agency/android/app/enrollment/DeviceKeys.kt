package agency.android.app.enrollment

import agency.android.client.node.ID_FORM
import agency.android.client.node.NodeAddress
import agency.android.client.pairing.PairingIdentity
import java.security.MessageDigest

internal data class KeyScope(val origin: String, val account: String) {
    init {
        require(origin == NodeAddress.parse(origin).origin)
        require(account.matches(ID_FORM))
    }
    val alias: String get() = "agency.device." + MessageDigest.getInstance("SHA-256")
        .digest("$origin\n$account".toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }
}

internal interface DeviceKeys {
    fun existing(scope: KeyScope): PairingIdentity?
    fun enroll(scope: KeyScope): PairingIdentity
}

/** The journal records public identity and a creation reservation, never private material. */
internal interface KeyJournal {
    fun read(alias: String): String?
    fun write(alias: String, publicKey: String)
}

internal interface HardwareKeys {
    fun contains(alias: String): Boolean
    fun create(alias: String)
    fun checkedPublicKey(alias: String): String
}

/** A lost key or interrupted creation cannot silently become a different signing identity. */
internal class ScopedDeviceKeys(
    private val journal: KeyJournal, private val hardware: HardwareKeys,
    private val identify: (String) -> PairingIdentity,
) : DeviceKeys {
    override fun existing(scope: KeyScope): PairingIdentity? {
        val alias = scope.alias
        val recorded = journal.read(alias)
        if (recorded == null) {
            if (hardware.contains(alias)) throw KeyUnavailable()
            return null
        }
        if (recorded.isEmpty() || !hardware.contains(alias)) throw KeyUnavailable()
        val publicKey = hardware.checkedPublicKey(alias)
        if (recorded != publicKey) throw KeyUnavailable()
        return identify(publicKey)
    }

    override fun enroll(scope: KeyScope): PairingIdentity {
        existing(scope)?.let { return it }
        val alias = scope.alias
        journal.write(alias, "") // Reserve before creating: interruption must fail closed.
        hardware.create(alias)
        val publicKey = hardware.checkedPublicKey(alias)
        val identity = identify(publicKey)
        journal.write(alias, identity.publicKey)
        return identity
    }
}
