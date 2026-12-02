package agency.android.app.admission.browser

import agency.android.client.node.NodeAddress
import android.content.Context
import android.content.Intent
import android.content.pm.verify.domain.DomainVerificationManager
import android.content.pm.verify.domain.DomainVerificationUserState

/** Verification establishes the destination's association; it does not authenticate the sending app. */
internal class AppLinkPolicy(private val host: String, private val verified: (String) -> Boolean) {
    fun allows(address: NodeAddress): Boolean = host.isNotEmpty() && address.origin == "https://$host" && verified(host)

    /** Neither an explicit component nor a referrer is evidence that a browser delivered this Intent. */
    fun callback(intent: Intent, address: NodeAddress, matchesAttempt: (String) -> Boolean): String? {
        if (intent.action != Intent.ACTION_VIEW || !allows(address)) return null
        val callback = intent.dataString ?: return null
        if (!matchesAttempt(callback)) return null
        return callback
    }
}

internal fun androidAppLinkPolicy(context: Context, host: String) = AppLinkPolicy(host) { expected ->
    runCatching {
        val state = context.getSystemService(DomainVerificationManager::class.java)
            ?.getDomainVerificationUserState(context.packageName)
        verifiedHost(state, expected)
    }.getOrDefault(false)
}

/** The selector restricts resolution to browser apps, rather than another app's handoff deep link. */
internal fun browserHandoff(url: String): Intent = Intent(Intent.ACTION_VIEW, android.net.Uri.parse(url)).apply {
    selector = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_APP_BROWSER)
    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
}

internal fun verifiedHost(state: DomainVerificationUserState?, host: String): Boolean =
    state?.isLinkHandlingAllowed == true &&
        state.hostToStateMap[host] == DomainVerificationUserState.DOMAIN_STATE_VERIFIED
