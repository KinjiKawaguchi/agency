package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.*
import agency.android.inbox.InboxTheme
import agency.android.inbox.InboxWords
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Rect
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import android.view.PixelCopy
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.net.ServerSocket
import java.net.SocketTimeoutException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

private const val PAGE = """<!doctype html><html><head><style>
body { margin:16px; font:16px sans-serif; color:#182b33; background:white }
.card { background:#17a398; width:180px; height:100px; border-radius:12px; margin:12px 0 }
button { padding:12px } p { line-height:1.6 }
</style></head><body><h2>A compact layout</h2><div class="card"></div>
<p>The heading and the two choices stay together.</p><p>More detail stays below.</p>
<div style="height:600px"></div><p>The end of the design.</p></body></html>"""

class MockTestActivity : ComponentActivity() {
    var headingBounds = Rect()
        private set
    var headingInk = 0
        private set

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val dark = intent.getBooleanExtra("dark", false)
        setContent { InboxTheme(dark = dark) { Surface { Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            headingInk = MaterialTheme.colorScheme.onSurface.toArgb()
            Text("Choose a layout", style = MaterialTheme.typography.headlineSmall,
                modifier = Modifier.onGloballyPositioned { coordinates ->
                    val bounds = coordinates.boundsInWindow()
                    headingBounds = Rect(bounds.left.toInt(), bounds.top.toInt(), bounds.right.toInt(), bounds.bottom.toInt())
                })
            Text("Alex · Design team", style = MaterialTheme.typography.labelLarge)
            ExplanationView(Explanation("Keep the choices near the heading.", Background("", "", "", emptyList()),
                listOf(Part.Mock("Compact layout", PAGE, "A heading above two choices, with detail below."))),
                "Alex", InboxWords.forLanguage("en"), false)
            Text("The author's mock stays inside this post.", style = MaterialTheme.typography.bodyMedium)
        } } } }
    }
}

/** Runs on a real WebView: Robolectric and layout previews cannot draw HTML. */
@RunWith(AndroidJUnit4::class)
class MockRenderingTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val arguments = InstrumentationRegistry.getArguments()

    @Test fun drawsStaticHtmlInsideTheAuthorFrame() {
        // Android uses ICU for regex, unlike the JVM tests' formatter runtime.
        for ((locale, expected) in listOf("en" to "Alex’s mock", "ja" to "Alex のモック")) {
            val words = InboxWords.forLanguage(locale)
            assertEquals(expected, words.text("explanation.mockBy", "author" to "Alex"))
            assertEquals(expected.replace("Alex", "{other}"), words.text("explanation.mockBy", "author" to "{other}"))
            assertEquals(expected.replace("Alex", "{author}"), words.text("explanation.mockBy"))
        }
        val intent = Intent(instrumentation.targetContext, MockTestActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK).putExtra("dark", arguments.getString("dark") == "true")
        val activity = instrumentation.startActivitySync(intent) as MockTestActivity
        try {
            val deadline = SystemClock.uptimeMillis() + 15_000
            var drawn = false
            while (!drawn && SystemClock.uptimeMillis() < deadline) {
                instrumentation.waitForIdleSync()
                SystemClock.sleep(200)
                val frame = frameOf(activity, deadline) ?: continue
                val bitmap = frame.bitmap
                drawn = hasTealCard(bitmap) && hasHeading(bitmap, frame.heading, frame.ink)
                if (drawn) save(bitmap)
                bitmap.recycle()
            }
            if (!drawn) {
                val bitmap = instrumentation.uiAutomation.takeScreenshot()
                save(bitmap)
                bitmap.recycle()
                instrumentation.runOnMainSync { reportViews(activity.window.decorView) }
            }
            assertTrue("The real WebView card and the native request heading must both draw", drawn)
        } finally { instrumentation.runOnMainSync { activity.finish() } }
    }

    private data class Frame(val bitmap: Bitmap, val heading: Rect, val ink: Int)

    /** Read the hardware-rendered window in the same coordinates as boundsInWindow. A display capture can show another surface. */
    private fun frameOf(activity: MockTestActivity, deadline: Long): Frame? {
        val copied = CountDownLatch(1)
        var result = PixelCopy.ERROR_SOURCE_NO_DATA
        var frame: Frame? = null
        instrumentation.runOnMainSync {
            val decor = activity.window.decorView
            if (!decor.isLaidOut || !decor.isShown || decor.width == 0 || decor.height == 0) return@runOnMainSync
            val bitmap = Bitmap.createBitmap(decor.width, decor.height, Bitmap.Config.ARGB_8888)
            frame = Frame(bitmap, Rect(activity.headingBounds), activity.headingInk)
            PixelCopy.request(activity.window, bitmap, {
                result = it
                copied.countDown()
            }, Handler(Looper.getMainLooper()))
        }
        val captured = frame ?: return null
        if (!copied.await(deadline - SystemClock.uptimeMillis(), TimeUnit.MILLISECONDS)) return null
        if (result == PixelCopy.SUCCESS) return captured
        android.util.Log.w("MockRenderingTest", "Window copy returned $result")
        captured.bitmap.recycle()
        return null
    }

    @Test fun scriptsNetworkFormsLinksAndRefreshCannotEscape() {
        val intent = Intent(instrumentation.targetContext, MockTestActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val activity = instrumentation.startActivitySync(intent)
        ServerSocket(4708, 8, java.net.InetAddress.getByName("127.0.0.1")).use { server ->
            server.soTimeout = 500
            var page: WebView? = null
            var failed = false
            try {
                instrumentation.runOnMainSync {
                    page = createMockWebView(activity, hostilePage()) { failed = true }
                    activity.setContentView(page)
                }
                SystemClock.sleep(1500)
                tap(page!!, 50f, 45f) // The SVG link whose address comes from set.
                tap(page!!, 50f, 135f) // The SVG link whose address comes from animate.
                tap(page!!, 50f, 225f) // The form's submit button.
                tap(page!!, 50f, 315f) // The ordinary link.
                SystemClock.sleep(500)
                try { server.accept().use { fail("The mock contacted the loopback server") } }
                catch (_: SocketTimeoutException) { /* No request left the WebView. */ }
                instrumentation.runOnMainSync {
                    assertNotNull(page)
                    assertFalse(page!!.settings.javaScriptEnabled)
                    assertFalse(failed)
                    assertEquals("about:blank", page!!.url)
                    assertEquals("Static mock", page!!.title)
                    page!!.destroy()
                }
            } finally { instrumentation.runOnMainSync { activity.finish() } }
        }
    }

    private fun hostilePage() = """<html><head><title>Static mock</title>
        <meta http-equiv="refresh" content="1;url=http://127.0.0.1:4708/refresh">
        <link rel="preconnect" href="http://127.0.0.1:4708/preconnect">
        <link rel="dns-prefetch" href="//example.test">
        <link rel="prefetch" href="http://127.0.0.1:4708/prefetch">
        <link rel="stylesheet" href="http://127.0.0.1:4708/style">
        <style>@import url('http://127.0.0.1:4708/css');</style></head><body style="margin:0">
        <svg width="200" height="180" style="display:block">
        <a><set attributeName="href" to="http://127.0.0.1:4708/set" begin="0s"/>
        <rect width="200" height="90" fill="teal"/><text x="10" y="45">Set link</text></a>
        <a><animate attributeName="href" values="http://127.0.0.1:4708/animate" dur="1s" fill="freeze"/>
        <rect y="90" width="200" height="90" fill="gray"/><text x="10" y="135">Animated link</text></a></svg>
        <form action="http://127.0.0.1:4708/post" method="post"><button style="width:200px;height:90px">Send</button></form>
        <a href="http://127.0.0.1:4708/link" style="display:block;height:90px">Open</a>
        <a href="http://127.0.0.1:4708/self" target="_self">Self</a>
        <a href="http://127.0.0.1:4708/top" target="_top">Top</a>
        <a href="http://127.0.0.1:4708/window" target="_blank">Window</a>
        <img src="http://127.0.0.1:4708/image" onerror="document.title='Script ran'"><iframe src="http://127.0.0.1:4708/frame"></iframe>
        <script>document.title='Script ran';location.href='http://127.0.0.1:4708/script'</script></body></html>"""

    private fun tap(view: WebView, cssX: Float, cssY: Float) {
        val position = IntArray(2)
        instrumentation.runOnMainSync { view.getLocationOnScreen(position) }
        val scale = view.resources.displayMetrics.density
        val x = position[0] + cssX * scale
        val y = position[1] + cssY * scale
        val at = SystemClock.uptimeMillis()
        for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
            val event = MotionEvent.obtain(at, SystemClock.uptimeMillis(), action, x, y, 0)
            instrumentation.sendPointerSync(event)
            event.recycle()
        }
    }

    private fun hasTealCard(bitmap: Bitmap): Boolean {
        var pixels = 0
        for (y in 0 until bitmap.height step 4) for (x in 0 until bitmap.width step 4)
            if (bitmap.getPixel(x, y) and 0xFFFFFF == 0x17A398) pixels++
        return pixels > 300
    }

    private fun hasHeading(bitmap: Bitmap, bounds: Rect, ink: Int): Boolean {
        if (!bounds.intersect(0, 0, bitmap.width, bitmap.height)) return false
        var pixels = 0
        for (y in bounds.top until bounds.bottom step 2) for (x in bounds.left until bounds.right step 2)
            if (bitmap.getPixel(x, y) == ink) pixels++
        return pixels > 20
    }

    private fun reportViews(view: View) {
        val detail = if (view is WebView) " url=${view.url} progress=${view.progress}" else ""
        android.util.Log.i("MockRenderingTest", "${view.javaClass.simpleName}: " +
            "${view.width}x${view.height} shown=${view.isShown} accelerated=${view.isHardwareAccelerated}$detail")
        if (view is ViewGroup) for (index in 0 until view.childCount) reportViews(view.getChildAt(index))
    }

    private fun save(bitmap: Bitmap) {
        val name = arguments.getString("capture") ?: "mock"
        val directory = File(instrumentation.targetContext.getExternalFilesDir(null), "mock-captures").apply { mkdirs() }
        File(directory, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }
}
