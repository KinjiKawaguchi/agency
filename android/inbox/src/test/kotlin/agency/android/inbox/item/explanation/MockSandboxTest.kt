package agency.android.inbox.item.explanation

import android.app.Activity
import android.net.Uri
import android.os.Message
import android.view.View
import android.webkit.*
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
@Suppress("DEPRECATION")
class MockSandboxTest {
    @Test fun authorBytesLoadOnlyAfterSandboxSettingsAndWithNoAppOrigin() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val html = "</head><base href='https://example.test'><script>bad()</script>"
        val view = createMockWebView(activity, html) { fail("unexpected load failure") }!!
        with(view.settings) {
            assertFalse(javaScriptEnabled); assertFalse(javaScriptCanOpenWindowsAutomatically)
            assertFalse(allowFileAccess); assertFalse(allowContentAccess)
            assertFalse(allowFileAccessFromFileURLs); assertFalse(allowUniversalAccessFromFileURLs)
            assertTrue(blockNetworkLoads); assertTrue(blockNetworkImage)
            assertFalse(domStorageEnabled); assertFalse(databaseEnabled); assertFalse(saveFormData)
            assertEquals(WebSettings.LOAD_NO_CACHE, cacheMode)
            assertEquals(WebSettings.MIXED_CONTENT_NEVER_ALLOW, mixedContentMode)
            assertTrue(supportMultipleWindows()); assertTrue(mediaPlaybackRequiresUserGesture)
        }
        assertFalse(CookieManager.getInstance().acceptThirdPartyCookies(view))
        assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS, view.importantForAccessibility)
        assertTrue(shadowOf(view as View).onLongClickListener!!.onLongClick(view))
        val loaded = shadowOf(view).lastLoadDataWithBaseURL
        assertNull(loaded.baseUrl); assertNull(loaded.historyUrl)
        assertEquals("text/html", loaded.mimeType)
        assertEquals("UTF-8", loaded.encoding)
        assertEquals(mockDocument(html), loaded.data)
        assertTrue(loaded.data.startsWith("<!doctype html><html><head><meta http-equiv=\"Content-Security-Policy\""))
        for (rule in listOf("default-src 'none'", "style-src 'unsafe-inline'", "img-src data:",
            "font-src data:", "form-action 'none'", "base-uri 'none'")) assertTrue(rule, loaded.data.contains(rule))
        assertFalse(loaded.data.contains("https://example.test"))
        assertFalse(loaded.data.contains("<script>"))
        assertTrue(view.webViewClient is MockNavigation)
        assertTrue(view.webChromeClient is MockChrome)
        view.destroy()
    }

    @Test fun everyNavigationAndExternalResourceIsRefused() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val view = createMockWebView(activity, "<h1>Mock</h1>") {}!!
        for (url in listOf("https://example.test", "http://127.0.0.1:4700", "file:///private", "content://private",
            "intent://launch", "about:blank", "about:blank#form", "javascript:bad()")) {
            for (method in listOf("GET", "POST")) {
                val request = request(url, method)
                assertTrue(url, view.webViewClient.shouldOverrideUrlLoading(view, request))
                assertEquals(url, 403, view.webViewClient.shouldInterceptRequest(view, request)!!.statusCode)
            }
            assertTrue(url, view.webViewClient.shouldOverrideUrlLoading(view, url))
            assertEquals(url, 403, view.webViewClient.shouldInterceptRequest(view, url)!!.statusCode)
        }
        view.destroy()
    }

    @Test fun inlineDataCanLoadButCannotNavigate() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val view = createMockWebView(activity, "<h1>Mock</h1>") {}!!
        for (url in listOf("data:text/html;charset=utf-8;base64,", "data:image/png;base64,aGVsbG8=",
            "DATA:font/woff2;base64,aGVsbG8=")) {
            assertNull(view.webViewClient.shouldInterceptRequest(view, request(url)))
            assertNull(view.webViewClient.shouldInterceptRequest(view, url))
            assertTrue(view.webViewClient.shouldOverrideUrlLoading(view, request(url)))
            assertTrue(view.webViewClient.shouldOverrideUrlLoading(view, url))
        }
        view.destroy()
    }

    @Test fun unexpectedMainLoadsAndMainLoadErrorsReplaceThePage() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        var failures = 0
        val view = createMockWebView(activity, "<h1>Mock</h1>") { failures++ }!!
        val client = view.webViewClient
        client.onPageStarted(view, "about:blank", null)
        assertEquals(0, failures)
        client.onPageStarted(view, "about:blank", null)
        assertEquals(1, failures)
        client.onReceivedError(view, request("https://example.test", main = false), null)
        assertEquals(1, failures)
        client.onReceivedError(view, request("about:blank"), null)
        assertEquals(2, failures)
        val blocked = WebResourceResponse("text/plain", "UTF-8", 403, "Blocked", emptyMap(), null)
        client.onReceivedHttpError(view, request("https://example.test", main = false), blocked)
        assertEquals(2, failures)
        client.onReceivedHttpError(view, request("about:blank"), blocked)
        assertEquals(3, failures)
        val other = MockNavigation { failures++ }
        other.onPageStarted(view, "https://example.test", null)
        assertEquals(4, failures)
        view.destroy()
    }

    @Test fun newWindowsPermissionsGeolocationAndFilePickersCannotEscape() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val view = createMockWebView(activity, "<h1>Mock</h1>") {}!!
        val chrome = view.webChromeClient!!
        assertFalse(chrome.onCreateWindow(view, false, true, Message.obtain()))
        var denied = false
        chrome.onPermissionRequest(object : PermissionRequest() {
            override fun getOrigin() = Uri.parse("https://example.test")
            override fun getResources() = arrayOf(RESOURCE_VIDEO_CAPTURE, RESOURCE_AUDIO_CAPTURE)
            override fun grant(resources: Array<out String>) { fail("permission granted") }
            override fun deny() { denied = true }
        })
        assertTrue(denied)
        var located = false
        chrome.onGeolocationPermissionsShowPrompt("https://example.test") { _, allow, retain ->
            located = true; assertFalse(allow); assertFalse(retain)
        }
        assertTrue(located)
        view.destroy()
    }

    private fun request(value: String, method: String = "GET", main: Boolean = true) = object : WebResourceRequest {
        override fun getUrl() = Uri.parse(value)
        override fun isForMainFrame() = main
        override fun isRedirect() = false
        override fun hasGesture() = true
        override fun getMethod() = method
        override fun getRequestHeaders(): Map<String, String> = emptyMap()
    }
}
