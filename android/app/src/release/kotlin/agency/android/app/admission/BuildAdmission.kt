package agency.android.app.admission

import agency.android.client.node.AppRelease

/** Release admission stays closed until the reviewed Android App Links exchange is available. */
internal fun buildAdmission(@Suppress("UNUSED_PARAMETER") release: AppRelease): Admission =
    Admission { throw AdmissionUnavailable() }
