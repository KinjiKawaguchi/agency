package agency.android.app.admission

import agency.android.client.organization.Organizations
import kotlinx.coroutines.flow.StateFlow

/** Optional organization reader supplied by an admitted node adapter. */
internal interface OrganizationHomeNode {
    /** Changes when the delegate behind this stable home handle changes. */
    val organizationSession: StateFlow<Any>
    fun organizations(): Organizations
}
