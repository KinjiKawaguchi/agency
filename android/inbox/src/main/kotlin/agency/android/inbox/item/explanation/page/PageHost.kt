package agency.android.inbox.item.explanation.page

import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.os.Message
import android.view.View
import android.webkit.ConsoleMessage
import android.webkit.CookieManager
import android.webkit.GeolocationPermissions
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.io.ByteArrayInputStream
import java.security.SecureRandom

/** The one origin the relay is served from. Nothing resolves it: the asset loader answers it, and any other request of the view ends at the proxy that is not there. */
internal const val RELAY_DOMAIN = "agency-page.invalid"
internal const val RELAY_ORIGIN = "https://$RELAY_DOMAIN"
private const val RELAY_URL = "$RELAY_ORIGIN/frame/page.html"
private const val ADAPTER_ASSET = "page-host/adapter.js"

/** The features of the installed web view, for the gate. */
internal fun hostFeatures(): HostFeatures = HostFeatures(
    hasDocumentStartScript = WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT),
    hasProxyOverride = WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE),
    hasWebMessageListener = WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER),
    hasRendererProcess = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROCESS) && WebViewCompat.isMultiProcessEnabled(),
)

/**
 * The web view that draws one request's page with its scripts, and nothing else: it loads the relay from the app's assets at an origin of its own, and every request of the view to any other
 * address ends there (a page's own `data:` and `blob:` images and its frame's `about:` document are the only other things it serves itself). It has no file, content, storage or network, opens
 * no window, answers no permission, takes no download, and offers the page nothing to fill in. It is made for one page and destroyed with it, and its storage is cleared before the next.
 *
 * The relay's words reach [onWord], and its words about the drawn page [onNews], only through the web message listener at the relay's origin, from its main frame, and with the run's secret. The page can write to the console, so the console
 * is never a channel; [onConsole] is for a measurement that watches what a page says, and is null in the app.
 *
 * The caller has already applied [PageProxy] and checked [gateOf]: this class does not draw a page in a process whose proxy is not the dead end.
 */
internal class PageHost(
    context: Context,
    private val onWord: (PageWord) -> Unit,
    private val onEnded: () -> Unit,
    private val onNews: (PageNews) -> Unit = {},
    private val onConsole: ((String) -> Unit)? = null,
) : HostedPage {
    private val secret = ByteArray(16).also(SecureRandom()::nextBytes).joinToString("") { "%02x".format(it) }
    private val appContext = context.applicationContext
    private val assets = WebViewAssetLoader.Builder()
        .setDomain(RELAY_DOMAIN)
        .setHttpAllowed(false)
        .addPathHandler("/frame/", RelayAssets(appContext))
        .build()
    private var isDestroyed = false

    override val view: WebView = WebView(context).also(::lock)

    /** Loads the relay. The relay says `ready` when it can be given a page. */
    override fun start() {
        val adapter = appContext.assets.open(ADAPTER_ASSET).bufferedReader().use { it.readText() }.replace("%SECRET%", secret)
        WebViewCompat.addDocumentStartJavaScript(view, adapter, setOf(RELAY_ORIGIN))
        WebViewCompat.addWebMessageListener(view, LISTENER_NAME, setOf(RELAY_ORIGIN)) { _, message: WebMessageCompat, sourceOrigin, isMainFrame, _ ->
            if (!isFromRelay(sourceOrigin, isMainFrame, RELAY_ORIGIN)) return@addWebMessageListener
            val data = message.data ?: return@addWebMessageListener
            readWord(data, secret)?.let(onWord) ?: readNews(data, secret)?.let(onNews)
        }
        view.loadUrl(RELAY_URL)
    }

    /** Gives the relay the page: one evaluation of a script whose only variable part is a literal. */
    override fun draw(content: PageContent) {
        val script = postToRelayScript(pageMessage(content))
        if (script.length > MOST_EVALUATION_CHARACTERS) return end()
        view.evaluateJavascript(script, null)
    }

    /** Takes the view away and clears what it kept: the next page starts from nothing. */
    override fun destroy() {
        if (isDestroyed) return
        isDestroyed = true
        view.stopLoading()
        view.loadUrl("about:blank")
        view.clearCache(true)
        view.clearHistory()
        @Suppress("DEPRECATION") view.clearFormData()
        WebStorage.getInstance().deleteAllData()
        CookieManager.getInstance().removeAllCookies(null)
        (view.parent as? android.view.ViewGroup)?.removeView(view)
        view.destroy()
    }

    private fun end() {
        if (isDestroyed) return
        destroy()
        onEnded()
    }

    @Suppress("DEPRECATION")
    private fun lock(view: WebView) {
        view.settings.apply {
            javaScriptEnabled = true
            javaScriptCanOpenWindowsAutomatically = false
            allowFileAccess = false
            allowContentAccess = false
            allowFileAccessFromFileURLs = false
            allowUniversalAccessFromFileURLs = false
            blockNetworkLoads = true
            domStorageEnabled = false
            databaseEnabled = false
            saveFormData = false
            cacheMode = WebSettings.LOAD_NO_CACHE
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            setGeolocationEnabled(false)
            setSupportMultipleWindows(true)
            mediaPlaybackRequiresUserGesture = true
            builtInZoomControls = true
            displayZoomControls = false
        }
        CookieManager.getInstance().setAcceptThirdPartyCookies(view, false)
        listOf("searchBoxJavaBridge_", "accessibility", "accessibilityTraversal").forEach(view::removeJavascriptInterface)
        // An autofill service keys on the app's package and would offer the owner's entries to the page's forms.
        view.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS
        view.webViewClient = PageNavigation(assets, ::end)
        view.webChromeClient = PageChrome(onConsole)
        view.setDownloadListener { _, _, _, _, _ -> }
    }
}

/** Serves the relay and refuses everything else, and ends the page when the view goes anywhere but the relay's own address, fails to load it, or loses its renderer. */
internal class PageNavigation(private val assets: WebViewAssetLoader, private val ended: () -> Unit) : WebViewClient() {
    private var isStarted = false

    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true
    @Suppress("DEPRECATION")
    override fun shouldOverrideUrlLoading(view: WebView, url: String) = true

    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? = resource(request.url)
    @Suppress("DEPRECATION")
    override fun shouldInterceptRequest(view: WebView, url: String): WebResourceResponse? = resource(Uri.parse(url))

    /**
     * The relay's two files by the asset loader, which answers only `https` at the relay's domain and nothing else; a page's own `data:` and `blob:` documents and its frame's `about:` one
     * by the view; every other address of every scheme is refused here.
     */
    private fun resource(uri: Uri): WebResourceResponse? {
        assets.shouldInterceptRequest(uri)?.let { return it }
        return if (uri.scheme?.lowercase() in OWN_SCHEMES) null else refused()
    }

    override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
        if (isStarted || url != RELAY_URL) {
            view.stopLoading()
            ended()
        }
        isStarted = true
    }

    override fun onReceivedError(view: WebView, request: WebResourceRequest, error: android.webkit.WebResourceError?) {
        if (request.isForMainFrame) ended()
    }
    override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, errorResponse: WebResourceResponse) {
        if (request.isForMainFrame) ended()
    }
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        handler.cancel()
        ended()
    }
    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
        ended()
        return true
    }

    private fun refused() = WebResourceResponse("text/plain", "UTF-8", 403, "Blocked", emptyMap(), ByteArrayInputStream(ByteArray(0)))

    private companion object {
        val OWN_SCHEMES = setOf("data", "blob", "about")
    }
}

/** Answers every question a page can put to the host with a no, and lets a measurement hear what a page writes to the console. */
internal class PageChrome(private val onConsole: ((String) -> Unit)?) : WebChromeClient() {
    override fun onConsoleMessage(message: ConsoleMessage): Boolean {
        onConsole?.invoke(message.message())
        return true
    }
    override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message) = false
    override fun onPermissionRequest(request: PermissionRequest) = request.deny()
    override fun onGeolocationPermissionsShowPrompt(origin: String, callback: GeolocationPermissions.Callback) = callback.invoke(origin, false, false)
    override fun onShowFileChooser(view: WebView, callback: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
        callback.onReceiveValue(null)
        return true
    }
    override fun onJsAlert(view: WebView, url: String, message: String, result: JsResult): Boolean {
        result.cancel()
        return true
    }
    override fun onJsConfirm(view: WebView, url: String, message: String, result: JsResult): Boolean {
        result.cancel()
        return true
    }
    override fun onJsPrompt(view: WebView, url: String, message: String, defaultValue: String, result: JsPromptResult): Boolean {
        result.cancel()
        return true
    }
}

/** The two files of the relay, copied from the web's at build time, and nothing else the app holds: any other name under the relay's path is not found. */
internal class RelayAssets(private val context: Context) : WebViewAssetLoader.PathHandler {
    override fun handle(path: String): WebResourceResponse? {
        val mime = FILES[path] ?: return null
        return WebResourceResponse(mime, "UTF-8", 200, "OK", HEADERS, context.assets.open("frame/$path"))
    }

    private companion object {
        val FILES = mapOf("page.html" to "text/html", "page.js" to "text/javascript")
        val HEADERS = mapOf("X-DNS-Prefetch-Control" to "off")
    }
}
