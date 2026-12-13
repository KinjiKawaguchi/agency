package agency.android.client.pairing

import agency.android.client.node.Failure
import agency.android.client.node.requireNode
import agency.android.client.node.pathId
import kotlinx.serialization.Serializable

/** Public values derived by the Rust facade from the platform key; contains no signing material. */
data class PairingIdentity(val publicKey: String, val deviceId: String, val pairingCode: String)

@Serializable
data class DeviceRequest(
    val publicKey: String,
    val deviceId: String,
    val pairingCode: String,
    val label: String,
    val custody: String? = null,
) {
    fun check(identity: PairingIdentity) {
        requireNode(publicKey == identity.publicKey && deviceId == identity.deviceId &&
            pairingCode == identity.pairingCode, Failure.PAIRING_MISMATCH)
    }
}

/** `addedAt`: when the version that added the device was signed, as the node wrote it; left out when the node gives none or one in a form this client does not read. */
@Serializable data class Device(
    val id: String, val publicKey: String, val label: String,
    @Serializable(with = OptionalTime::class) val addedAt: String? = null,
)
@Serializable data class OrgDevices(val org: String, val devices: List<Device>)
@Serializable data class DeviceList(val orgs: List<OrgDevices>, val requests: List<DeviceRequest>)

sealed interface PairingStatus {
    data object NotRequested : PairingStatus
    data class Waiting(val code: String) : PairingStatus
    data class Ready(val org: String, val deviceId: String) : PairingStatus
}

/** A request is not approval. Only the selected org's membership can make this key ready. */
fun pairingStatus(list: DeviceList, org: String, identity: PairingIdentity): PairingStatus {
    val devices = list.orgs.filter { it.org == org }.flatMap { it.devices }
    val member = devices.firstOrNull { it.publicKey == identity.publicKey }
    if (member != null) {
        // Device ids may be chosen by the person. Keep the node's signing id.
        return PairingStatus.Ready(org, pathId(member.id))
    }
    val request = list.requests.firstOrNull { it.publicKey == identity.publicKey }
        ?: return PairingStatus.NotRequested
    request.check(identity)
    return PairingStatus.Waiting(identity.pairingCode)
}

@Serializable
internal data class DeviceRequestInput(val label: String, val publicKey: String, val custody: String)
