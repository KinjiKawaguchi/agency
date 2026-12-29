package agency.android.app.admission

import kotlinx.coroutines.flow.*

import agency.android.client.held.HeldApprovalResult
import agency.android.client.held.HeldTermsResult
import agency.android.client.node.*
import agency.android.client.pairing.PairingIdentity

internal class ClientHomeNode(private val client: NodeClient) : HomeNode, ConversationHomeNode, OrganizationHomeNode, NodeFactsHomeNode, PageLibrariesHomeNode, PluginsHomeNode, DestinationsHomeNode, MetricsHomeNode, DeviceChangesHomeNode, DecisionLogHomeNode, HeldApprovalsHomeNode, SeatClaimsHomeNode {
    override val organizationSession: StateFlow<Any> = MutableStateFlow<Any>(Any()).asStateFlow()
    override fun organizations() = client.organizations()
    override fun conversations() = client.conversations()
    override fun nodeVersion() = client.nodeVersion()
    override fun pageLibraryBytes(url: String) = client.pageLibraries()?.bytesOf(url)
    override val seatClaims: agency.android.client.organization.claims.SeatClaims = ClientSeatClaims { client.seatClaims() }
    override fun plugins() = client.plugins()
    override fun switchPlugin(plugin: String, on: Boolean) = client.pluginSwitches().switch(plugin, on)
    override fun destinations() = client.destinations()
    override fun metrics(days: Int) = client.metrics(days)
    override fun decisionLog() = client.decisionLog()
    override fun sendDeviceChange(signedChange: String) = client.deviceChanges().send(signedChange)
    override fun heldApprovalTerms(org: String, handle: String): HeldTermsResult = try {
        client.heldApprovals()?.terms(org, handle) ?: HeldTermsResult.Failed(Failure.UPDATE_NODE)
    } catch (failure: NodeFailure) { HeldTermsResult.Failed(failure.reason) }
    override fun sendHeldApproval(org: String, handle: String, signedApproval: String): HeldApprovalResult = try {
        client.heldApprovals()?.approve(org, handle, signedApproval) ?: HeldApprovalResult.Failed(Failure.UPDATE_NODE)
    } catch (failure: NodeFailure) { HeldApprovalResult.Failed(failure.reason) }
    override fun inbox() = client.inbox()
    override fun decisionTime() = client.decisionTime()
    override fun sendDecision(submission: SignedDecisionSubmission) = client.sendDecision(submission)
    override fun devices() = client.devices()
    override fun requestDevice(label: String, identity: PairingIdentity) = client.requestHardwareDevice(label, identity)
}
