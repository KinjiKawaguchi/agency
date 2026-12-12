package agency.android.inbox.item.explanation

import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.os.Message
import android.view.View
import android.webkit.*
import java.io.ByteArrayInputStream

/** No app origin, bridge, shared storage or network is available to this document. */
internal fun createMockWebView(context: Context, html: String, failed: () -> Unit): WebView? {
    var view: WebView? = null
    return try {
        WebView(context).also {
            view = it
            configureMockWebView(it, failed)
            it.loadDataWithBaseURL(null, mockDocument(html), "text/html", "UTF-8", null)
        }
    } catch (_: LinkageError) {
        view?.destroy()
        null
    } catch (_: RuntimeException) {
        view?.destroy()
        null
    }
}

@Suppress("DEPRECATION")
internal fun configureMockWebView(view: WebView, failed: () -> Unit) {
    view.settings.apply {
        javaScriptEnabled = false
        javaScriptCanOpenWindowsAutomatically = false
        allowFileAccess = false
        allowContentAccess = false
        allowFileAccessFromFileURLs = false
        allowUniversalAccessFromFileURLs = false
        blockNetworkLoads = true
        blockNetworkImage = true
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
    view.webViewClient = MockNavigation(failed)
    view.webChromeClient = MockChrome()
    view.setDownloadListener { _, _, _, _, _ -> }
    view.isLongClickable = false
    view.setOnLongClickListener { true }
    // The native frame supplies the author's fallback; HTML cannot add accessible app-like actions.
    view.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
}

internal class MockNavigation(private val failed: () -> Unit) : WebViewClient() {
    private var started = false

    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true
    @Suppress("DEPRECATION")
    override fun shouldOverrideUrlLoading(view: WebView, url: String) = true
    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest) = resource(request.url)
    @Suppress("DEPRECATION")
    override fun shouldInterceptRequest(view: WebView, url: String) = resource(Uri.parse(url))

    override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
        if (started || url != "about:blank") { view.stopLoading(); failed() }
        started = true
    }

    override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError?) {
        if (request.isForMainFrame) failed()
    }
    override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, errorResponse: WebResourceResponse) {
        if (request.isForMainFrame) failed()
    }
    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        handler.cancel()
        failed()
    }
    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
        failed()
        return true
    }

    // WebView intercepts its inline bootstrap and data images too; neither fetches an external resource.
    // Navigation stays refused separately, including navigation to a data URL.
    private fun resource(uri: Uri): WebResourceResponse? = if (uri.scheme.equals("data", ignoreCase = true)) null
        else WebResourceResponse("text/plain", "UTF-8", 403, "Blocked", emptyMap(), ByteArrayInputStream(ByteArray(0)))
}

internal open class MockChrome : WebChromeClient() {
    override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message) = false
    override fun onPermissionRequest(request: PermissionRequest) = request.deny()
    override fun onGeolocationPermissionsShowPrompt(origin: String, callback: GeolocationPermissions.Callback) =
        callback.invoke(origin, false, false)
    override fun onShowFileChooser(view: WebView, callback: ValueCallback<Array<android.net.Uri>>,
        params: FileChooserParams): Boolean { callback.onReceiveValue(null); return true }
    override fun onJsAlert(view: WebView, url: String, message: String, result: JsResult): Boolean {
        result.cancel(); return true
    }
    override fun onJsConfirm(view: WebView, url: String, message: String, result: JsResult): Boolean {
        result.cancel(); return true
    }
    override fun onJsPrompt(view: WebView, url: String, message: String, defaultValue: String,
        result: JsPromptResult): Boolean { result.cancel(); return true }
}
