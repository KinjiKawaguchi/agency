package agency.android.app.desk

import agency.android.app.admission.OrganizationHomeNode
import agency.android.organization.OrganizationTreeRoute
import androidx.compose.runtime.*

/** Organization destination supplied to the shell by the admitted host. */
@Composable
internal fun HostOrganizations(home: OrganizationHomeNode, onSelect: ((String, String) -> Unit)?) {
    key(home) {
        val session by home.organizationSession.collectAsState()
        OrganizationTreeRoute(session, home::organizations, onSelect)
    }
}
