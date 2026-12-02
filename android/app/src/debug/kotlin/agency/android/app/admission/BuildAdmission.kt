package agency.android.app.admission

import agency.android.client.node.*
import agency.android.client.pairing.*
import java.net.URI

internal fun buildAdmission(release: AppRelease): Admission = DevelopmentAdmission(release)

/** Only debug builds can open disposable development nodes without admission. */
internal class DevelopmentAdmission(private val release: AppRelease) : Admission {
    override fun open(address: NodeAddress): HomeNode {
        val uri = URI(address.origin)
        if (uri.scheme != "http" || uri.host !in setOf("127.0.0.1", "[::1]") || uri.port !in 4700..4799) {
            throw AdmissionUnavailable()
        }
        return ClientHomeNode(NodeClient(address, release))
    }
}

private class ClientHomeNode(private val client: NodeClient) : HomeNode {
    override fun inbox() = client.inbox()
    override fun decisionTime() = client.decisionTime()
    override fun sendDecision(submission: SignedDecisionSubmission) = client.sendDecision(submission)
    override fun devices() = client.devices()
    override fun requestDevice(label: String, identity: PairingIdentity) = client.requestHardwareDevice(label, identity)
}
