package agency.android.app.admission

import kotlinx.coroutines.flow.*

import agency.android.client.node.*
import agency.android.client.pairing.PairingIdentity

internal class ClientHomeNode(private val client: NodeClient) : HomeNode, ConversationHomeNode, OrganizationHomeNode, NodeFactsHomeNode, PageLibrariesHomeNode, PluginsHomeNode, DestinationsHomeNode, MetricsHomeNode, DeviceChangesHomeNode, DecisionLogHomeNode {
    override val organizationSession: StateFlow<Any> = MutableStateFlow<Any>(Any()).asStateFlow()
    override fun organizations() = client.organizations()
    override fun conversations() = client.conversations()
    override fun nodeVersion() = client.nodeVersion()
    override fun pageLibraryBytes(url: String) = client.pageLibraries()?.bytesOf(url)
    override fun plugins() = client.plugins()
    override fun switchPlugin(plugin: String, on: Boolean) = client.pluginSwitches().switch(plugin, on)
    override fun destinations() = client.destinations()
    override fun metrics(days: Int) = client.metrics(days)
    override fun decisionLog() = client.decisionLog()
    override fun sendDeviceChange(signedChange: String) = client.deviceChanges().send(signedChange)
    override fun inbox() = client.inbox()
    override fun decisionTime() = client.decisionTime()
    override fun sendDecision(submission: SignedDecisionSubmission) = client.sendDecision(submission)
    override fun devices() = client.devices()
    override fun requestDevice(label: String, identity: PairingIdentity) = client.requestHardwareDevice(label, identity)
}
