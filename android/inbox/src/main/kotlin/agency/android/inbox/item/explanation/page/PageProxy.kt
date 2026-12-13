package agency.android.inbox.item.explanation.page

import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.WebViewFeature
import java.util.concurrent.Executor

/**
 * The proxy of every web view of the process that draws a page: a proxy that is not there, with no rule of the web view's own left in (no loopback, link-local or simple-name exception),
 * so that a connection the page makes by any means ends at a closed local port and nothing is sent anywhere. It is set once, when the process starts, and never cleared: the process draws
 * pages and nothing else.
 */
internal object PageProxy {
    internal const val DEAD_END = "http://127.0.0.1:9"

    /** The override's configuration: one rule, the dead end, and no rule of the web view's own. Built apart from [apply] so that a test can read what it holds. */
    internal fun deadEndConfig(): ProxyConfig = ProxyConfig.Builder().removeImplicitRules().addProxyRule(DEAD_END).build()

    @Volatile
    var isApplied = false
        private set

    /** Asks for the override; [then] runs once the web view says it is applied. Where the feature is missing, or the call fails, [then] never runs and [isApplied] stays false. */
    fun apply(executor: Executor, then: () -> Unit) {
        if (isApplied) return then()
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) return
        val config = try {
            deadEndConfig()
        } catch (_: RuntimeException) {
            return
        }
        try {
            ProxyController.getInstance().setProxyOverride(config, executor) {
                isApplied = true
                then()
            }
        } catch (_: RuntimeException) {
            // The override was not made: the gate stays closed.
        }
    }
}
