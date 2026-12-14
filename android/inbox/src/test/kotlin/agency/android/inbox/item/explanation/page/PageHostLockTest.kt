package agency.android.inbox.item.explanation.page

import android.app.Activity
import android.net.Uri
import android.os.Message
import android.view.View
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebView
import androidx.webkit.WebViewAssetLoader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** What the page host's web view allows, and which requests it serves: the relay's two files, and nothing else the app holds or the device reaches. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
@Suppress("DEPRECATION")
class PageHostLockTest {
    private var ended = 0
    private val navigation = PageNavigation(WebViewAssetLoader.Builder().setDomain(RELAY_DOMAIN).setHttpAllowed(false).addPathHandler("/frame/", RelayAssets(RuntimeEnvironment.getApplication())).build()) { ended += 1 }
    private val view get() = WebView(RuntimeEnvironment.getApplication())

    private fun status(address: String): Int? = navigation.shouldInterceptRequest(view, Uri.parse(address).let(::request))?.statusCode

    private fun request(uri: Uri) = object : WebResourceRequest {
        override fun getUrl() = uri
        override fun isForMainFrame() = false
        override fun isRedirect() = false
        override fun hasGesture() = false
        override fun getMethod() = "GET"
        override fun getRequestHeaders() = emptyMap<String, String>()
    }

    @Test fun theRelaysTwoFilesAreServedAndNothingElseUnderItsPath() {
        for (name in listOf("page.html", "page.js")) {
            val response = navigation.shouldInterceptRequest(view, request(Uri.parse("$RELAY_ORIGIN/frame/$name")))
            assertNotNull(response)
            assertTrue(response!!.statusCode != 403)
            assertTrue(response.data.readBytes().isNotEmpty())
        }
        for (other in listOf("/frame/adapter.js", "/frame/", "/page-host/adapter.js", "/", "/frame/../page-host/adapter.js", "/frame/page.html.map")) assertEquals(other, 403, status("$RELAY_ORIGIN$other"))
    }

    @Test fun theRelaysDocumentSwitchesTheDnsPrefetchOff() {
        val response = navigation.shouldInterceptRequest(view, request(Uri.parse("$RELAY_ORIGIN/frame/page.html")))!!
        assertEquals("off", response.responseHeaders["X-DNS-Prefetch-Control"])
    }

    @Test fun everyOtherAddressOfEverySchemeIsRefused() {
        val addresses = listOf(
            "https://example.test/x", "http://example.test/x", "http://$RELAY_DOMAIN/frame/page.html", "https://$RELAY_DOMAIN.example.test/frame/page.html", "https://sub.$RELAY_DOMAIN/frame/page.html",
            "file:///data/data/x/databases/a.db", "file:///android_asset/page-host/adapter.js", "content://com.example.provider/item/1", "ftp://example.test/x", "ws://example.test/", "wss://example.test/", "intent://x#Intent;end", "javascript:alert(1)",
        )
        for (address in addresses) assertEquals(address, 403, status(address))
    }

    @Test fun thePagesOwnDocumentsAreLeftToTheView() {
        for (address in listOf("data:text/html,x", "blob:https://$RELAY_DOMAIN/abc", "about:srcdoc", "about:blank", "DATA:text/plain,x")) assertNull(address, status(address))
    }

    @Test fun everyNavigationIsRefusedAndAnythingButTheRelayEndsThePage() {
        val target = view
        assertTrue(navigation.shouldOverrideUrlLoading(target, request(Uri.parse("https://example.test/"))))
        assertTrue(navigation.shouldOverrideUrlLoading(target, "$RELAY_ORIGIN/frame/page.html"))
        navigation.onPageStarted(target, "https://example.test/", null)
        assertEquals(1, ended)
    }

    @Test fun theRelayLoadedTwiceEndsThePage() {
        val target = view
        navigation.onPageStarted(target, "$RELAY_ORIGIN/frame/page.html", null)
        assertEquals(0, ended)
        navigation.onPageStarted(target, "$RELAY_ORIGIN/frame/page.html", null)
        assertEquals(1, ended)
    }

    @Test fun theViewIsLockedAndOffersThePageNothingToFillIn() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val host = PageHost(activity, onWord = {}, onEnded = {})
        with(host.view.settings) {
            assertTrue(javaScriptEnabled); assertFalse(javaScriptCanOpenWindowsAutomatically)
            assertFalse(allowFileAccess); assertFalse(allowContentAccess)
            assertFalse(allowFileAccessFromFileURLs); assertFalse(allowUniversalAccessFromFileURLs)
            assertTrue(blockNetworkLoads); assertFalse(domStorageEnabled); assertFalse(databaseEnabled); assertFalse(saveFormData)
        }
        assertEquals(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS, host.view.importantForAutofill)
        assertTrue(host.view.webChromeClient is PageChrome)
        assertTrue(host.view.webViewClient is PageNavigation)
    }

    private fun hostOf(onEnded: () -> Unit = {}) = PageHost(Robolectric.buildActivity(Activity::class.java).setup().get(), onWord = {}, onEnded = onEnded)

    @Test fun aPageCanOpenNoWindow() {
        val host = hostOf()
        val chrome = host.view.webChromeClient!!
        assertFalse(chrome.onCreateWindow(host.view, false, true, Message.obtain()))
        assertFalse(chrome.onCreateWindow(host.view, true, false, Message.obtain()))
    }

    @Test fun everyPermissionRequestOfAPageIsDeniedAndNoneGranted() {
        val host = hostOf()
        var denied = 0
        host.view.webChromeClient!!.onPermissionRequest(object : PermissionRequest() {
            override fun getOrigin() = Uri.parse("https://example.test")
            override fun getResources() = arrayOf(RESOURCE_VIDEO_CAPTURE, RESOURCE_AUDIO_CAPTURE)
            override fun grant(resources: Array<out String>) = throw AssertionError("a permission was granted")
            override fun deny() { denied += 1 }
        })
        assertEquals(1, denied)
    }

    @Test fun aDownloadTheViewIsAskedForStartsNothing() {
        val host = hostOf()
        val listener = shadowOf(host.view).downloadListener
        assertNotNull("the view has a download listener of its own, so that the system's is never asked", listener)
        listener!!.onDownloadStart("https://example.test/a.bin", "agent", "attachment", "application/octet-stream", 10L)
        assertNull(shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity)
    }

    @Test fun aRendererThatIsGoneEndsThePageAndTheViewGoesWithIt() {
        var count = 0
        val host = hostOf { count += 1 }
        val gone = object : RenderProcessGoneDetail() {
            override fun didCrash() = true
            override fun rendererPriorityAtExit() = 0
        }
        assertTrue("the app is told the loss is handled: it would go down with the renderer otherwise", (host.view.webViewClient as PageNavigation).onRenderProcessGone(host.view, gone))
        assertEquals(1, count)
        assertTrue(shadowOf(host.view).wasDestroyCalled())
    }

    @Test fun aPageTooLargeForOneEvaluationEndsWithoutBeingSent() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        var count = 0
        val host = PageHost(activity, onWord = {}, onEnded = { count += 1 })
        host.draw(PageContent("x".repeat(MOST_EVALUATION_CHARACTERS), "fallback", emptyList()))
        assertEquals(1, count)
    }
}
