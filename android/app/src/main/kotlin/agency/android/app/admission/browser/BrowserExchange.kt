package agency.android.app.admission.browser

import agency.android.client.node.AppRelease
import agency.android.client.node.NodeAddress
import agency.android.client.signin.SignInExchange

internal class BrowserCredential(val address: NodeAddress, val token: String) {
    override fun toString() = "BrowserCredential(redacted)"
}

internal interface BrowserExchange {
    fun begin(address: NodeAddress): String
    fun matches(callback: String): Boolean
    fun complete(callback: String): BrowserCredential
    fun cancel()
}

internal class VerifiedBrowserExchange(release: AppRelease, policy: AppLinkPolicy) : BrowserExchange {
    private val exchange = SignInExchange(release, policy::allows)
    override fun begin(address: NodeAddress) = exchange.begin(address).url
    override fun matches(callback: String) = exchange.matchesCallback(callback)
    override fun complete(callback: String) = exchange.complete(callback).let { BrowserCredential(it.address, it.token) }
    override fun cancel() = exchange.cancel()
}
