package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.organization.*
import androidx.compose.runtime.Composable

@Composable
internal fun OrganizationBrowser(read: OrganizationTreeRead, onRetry: (String?) -> Unit, source: UnitStates) {
    OrganizationTreeScreen(read, onRetry, null)
}
@Composable
internal fun UnitStatePanel(chart: OrganizationChart, unit: String,
    agents: Map<String, UnitRead<List<AgentState>>>, flows: Map<String, FlowReading>) {}
