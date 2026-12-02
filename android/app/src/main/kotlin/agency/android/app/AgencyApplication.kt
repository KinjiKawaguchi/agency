package agency.android.app

import agency.android.app.admission.Admission
import agency.android.app.admission.buildAdmission
import agency.android.client.node.AppRelease
import android.app.Application

/** One in-memory callback attempt across activity recreation; no attempt survives process death. */
open class AgencyApplication : Application() {
    internal open val admission: Admission by lazy {
        buildAdmission(this, AppRelease(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE.toString()))
    }
}
