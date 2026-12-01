package agency.android.app.admission

import agency.android.client.inbox.InboxSnapshot
import agency.android.client.node.*
import agency.android.client.pairing.*
import java.net.URI

/** Admission supplies a node session; enrollment never obtains admission credentials. */
internal fun interface Admission {
    fun open(address: NodeAddress): HomeNode
}

internal interface HomeNode {
    fun inbox(): InboxSnapshot
    fun devices(): DeviceList
    fun requestDevice(label: String, identity: PairingIdentity): DeviceRequest
}

/** Temporary development adapter. Replace with the reviewed Android App Links exchange. */
internal class DevelopmentAdmission(private val release: AppRelease) : Admission {
    override fun open(address: NodeAddress): HomeNode {
        val uri = URI(address.origin)
        if (uri.scheme != "http" || uri.host !in setOf("127.0.0.1", "[::1]") || uri.port !in 4700..4799) {
            throw AdmissionUnavailable()
        }
        return ClientHomeNode(NodeClient(address, release))
    }
}

internal class AdmissionUnavailable : Exception("Android sign-in is not available for this node.")

private class ClientHomeNode(private val client: NodeClient) : HomeNode {
    override fun inbox() = client.inbox()
    override fun devices() = client.devices()
    override fun requestDevice(label: String, identity: PairingIdentity) = client.requestHardwareDevice(label, identity)
}
