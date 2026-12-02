package agency.android.app.admission.browser

import agency.android.app.BuildConfig
import agency.android.app.admission.Admission
import agency.android.app.admission.ClientHomeNode
import agency.android.app.admission.credentials.CredentialLifecycle
import agency.android.app.admission.credentials.androidCredentialStore
import agency.android.client.node.AppRelease
import agency.android.client.node.NodeClient
import android.content.Context

internal fun androidBrowserAdmission(context: Context, release: AppRelease): Admission {
    val policy = androidAppLinkPolicy(context, BuildConfig.APP_LINK_HOST)
    return BrowserAdmission(policy, CredentialLifecycle(androidCredentialStore(context)),
        { VerifiedBrowserExchange(release, policy) }, { context.startActivity(browserHandoff(it)) },
        { address, token -> ClientHomeNode(NodeClient.admitted(address, release, token)) })
}
