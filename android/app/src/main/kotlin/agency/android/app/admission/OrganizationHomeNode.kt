package agency.android.app.admission

import agency.android.client.organization.Organizations

/** Optional organization reader supplied by an admitted node adapter. */
internal interface OrganizationHomeNode {
    fun organizations(): Organizations
}
