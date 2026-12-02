package agency.android.app.admission

import agency.android.app.admission.browser.androidBrowserAdmission
import agency.android.client.node.AppRelease
import android.content.Context

/** An unset host or failed platform verification refuses admission before browser or network work. */
internal fun buildAdmission(context: Context, release: AppRelease): Admission = androidBrowserAdmission(context, release)
