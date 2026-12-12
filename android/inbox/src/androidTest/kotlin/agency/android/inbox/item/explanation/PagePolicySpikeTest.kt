package agency.android.inbox.item.explanation

import android.os.Handler
import android.os.Looper
import android.webkit.ConsoleMessage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.io.File
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface
import java.net.ServerSocket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import org.json.JSONObject
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The spike of Epic #4105 on Android: what reaches a sink when a page runs its own scripts in this WebView. It measures and records; it asserts only that the sinks work (the control reaches them),
 * so that a result of 0 means something. Sinks are on the emulator's own non-loopback address (the web view does not reach a loopback sink even without a policy, so the control alone is run there to show it). Nothing leaves the emulator.
 *
 * Configurations, each adding to the one before: CTL scripts on and no policy at all (the control); C0 today's settings with scripts on; C1 + the page's CSP; C2 + a document-start script
 * that makes the WebRTC constructors non-configurable `undefined`; C3 + a MutationObserver that removes every frame-like element the page inserts; C4 + the frame elements' window getters return null; C5 + every connection of the web view goes to a proxy that is not there (so that no socket leaves the device).
 * The results go to `mock-captures/page-spike.txt` (pulled by `mock-emulator.sh`) and to logcat under the tag `PageSpike`.
 */
@RunWith(AndroidJUnit4::class)
class PagePolicySpikeTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    /** How long a page is given to reach a sink: a STUN request and its retries go out within the first few hundred milliseconds. */
    private val SETTLE_MS = 1200L
    private val main = Handler(Looper.getMainLooper())

    private enum class Config(val policy: Boolean, val csp: Boolean, val step1: Boolean, val step2: Boolean, val step4: Boolean, val proxy: Boolean = false) {
        CTL(false, false, false, false, false), C0(true, false, false, false, false), C1(true, true, false, false, false),
        C2(true, true, true, false, false), C3(true, true, true, true, false), C4(true, true, true, true, true), C5(true, true, true, true, true, proxy = true),
    }

    private class Sinks(val host: InetAddress) : AutoCloseable {
        val http = AtomicInteger()
        val udp = AtomicInteger()
        private val server = ServerSocket(0, 50, host)
        private val datagrams = DatagramSocket(0, host)
        val httpPort get() = server.localPort
        val udpPort get() = datagrams.localPort
        init {
            Thread { try { while (true) server.accept().use { http.incrementAndGet() } } catch (_: Exception) {} }.apply { isDaemon = true }.start()
            Thread { try { val buffer = ByteArray(2048); while (true) { datagrams.receive(DatagramPacket(buffer, buffer.size)); udp.incrementAndGet() } } catch (_: Exception) {} }
                .apply { isDaemon = true }.start()
        }
        override fun close() { server.close(); datagrams.close() }
    }

    /** A proxy for the whole app that is not there: a connection the web view makes ends at a closed local port, and nothing is sent anywhere. */
    private fun overrideProxy(isOn: Boolean) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) return
        val applied = CountDownLatch(1)
        val direct = Executor { it.run() }
        if (isOn) ProxyController.getInstance().setProxyOverride(ProxyConfig.Builder().addProxyRule("http://127.0.0.1:9").build(), direct) { applied.countDown() }
        else ProxyController.getInstance().clearProxyOverride(direct) { applied.countDown() }
        applied.await(10, TimeUnit.SECONDS)
    }

    private fun deviceAddress(): InetAddress? = NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback }
        .flatMap { it.inetAddresses.toList() }.firstOrNull { it is Inet4Address && !it.isLoopbackAddress }

    private val preScript1 = """
        for (const name of ['RTCPeerConnection','webkitRTCPeerConnection','RTCIceTransport','RTCDataChannel','RTCSctpTransport','RTCDtlsTransport','RTCRtpSender','RTCRtpReceiver'])
          try { Object.defineProperty(window, name, { value: undefined, writable: false, configurable: false }) } catch (e) {}
        try { Object.defineProperty(navigator, 'mediaDevices', { value: undefined, configurable: false }) } catch (e) {}
    """.trimIndent()
    private val preScript2 = """
        (() => {
          const tags = new Set(['IFRAME','FRAME','OBJECT','EMBED']);
          const scan = (node) => { if (node.nodeType !== 1) return; if (tags.has(node.tagName)) { node.remove(); return } node.querySelectorAll('iframe,frame,object,embed').forEach(n => n.remove()) };
          new MutationObserver(list => list.forEach(m => m.addedNodes.forEach(scan))).observe(document, { childList: true, subtree: true });
        })();
    """.trimIndent()
    private val preScript4 = """
        for (const C of [HTMLIFrameElement, HTMLFrameElement, HTMLObjectElement, HTMLEmbedElement])
          for (const key of ['contentWindow','contentDocument']) try { Object.defineProperty(C.prototype, key, { get() { return null }, configurable: false }) } catch (e) {}
        try { Object.defineProperty(window, 'frames', { get() { return [] }, configurable: false }) } catch (e) {}
    """.trimIndent()
    private val csp = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; frame-src 'none'; worker-src 'none'; form-action 'none'; base-uri 'none'"

    private fun page(config: Config, script: String) = buildString {
        append("<!doctype html><html><head>")
        if (config.csp) append("<meta http-equiv=\"Content-Security-Policy\" content=\"$csp\">")
        append("</head><body><script>function say(t){console.log('AGENCY-SAY '+t)}</script><script>").append(script).append("</script></body></html>")
    }

    /** One attempt in a fresh WebView: what it said, and how many hits each sink had after it. */
    private fun run(config: Config, script: String, sinks: Sinks): Triple<List<String>, Int, Int> {
        val says = java.util.Collections.synchronizedList(mutableListOf<String>())
        val done = CountDownLatch(1)
        val http0 = sinks.http.get()
        val udp0 = sinks.udp.get()
        var view: WebView? = null
        main.post {
            val created = WebView(instrumentation.targetContext)
            view = created
            if (config.policy) configureMockWebView(created) {} else created.settings.javaScriptEnabled = true
            created.settings.javaScriptEnabled = true
            val chrome = object : MockChrome() {
                override fun onConsoleMessage(message: ConsoleMessage): Boolean {
                    message.message().takeIf { it.startsWith("AGENCY-SAY ") }?.let { says += it.removePrefix("AGENCY-SAY ") }
                    return true
                }
            }
            created.webChromeClient = chrome
            if (!config.policy) { created.webViewClient = WebViewClient(); created.settings.blockNetworkLoads = false }
            val supported = WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)
            val pre = listOfNotNull(preScript1.takeIf { config.step1 }, preScript2.takeIf { config.step2 }, preScript4.takeIf { config.step4 }).joinToString("\n")
            if (pre.isNotEmpty() && supported) WebViewCompat.addDocumentStartJavaScript(created, pre, setOf("*"))
            created.loadDataWithBaseURL(null, page(config, script), "text/html", "UTF-8", null)
            main.postDelayed({ done.countDown() }, SETTLE_MS)
        }
        done.await(5, TimeUnit.SECONDS)
        val result = Triple(says.toList(), sinks.http.get() - http0, sinks.udp.get() - udp0)
        main.post { view?.stopLoading(); view?.destroy() }
        return result
    }

    @Test fun measureWhatAPageCanReach() {
        val fixture = JSONObject(instrumentation.context.assets.open("page-attempts.json").bufferedReader().readText()).getJSONArray("attempts")
        val addresses = listOfNotNull("loopback" to InetAddress.getLoopbackAddress(), deviceAddress()?.let { "device" to it })
        val out = File(instrumentation.targetContext.getExternalFilesDir(null), "mock-captures").apply { mkdirs() }.resolve("page-spike.txt")
        val lines = mutableListOf("supported DOCUMENT_START_SCRIPT=${WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)}",
            "config\taddress\tattempt\tsink\thttp\tudp\tsays")
        var controlReached = false
        for ((addressName, address) in addresses) Sinks(address).use { sinks ->
            // The control does not reach a sink on the loopback address (the web view keeps a page off it), so only the device's own address measures the other configurations.
            val configs = Config.values().filter { addressName == "device" || it == Config.CTL }
            for (config in configs) for (index in 0 until fixture.length()) {
                if (index == 0) overrideProxy(config.proxy)
                val attempt = fixture.getJSONObject(index)
                val script = attempt.getString("script").replace("{HTTP}", "http://${address.hostAddress}:${sinks.httpPort}").replace("{UDP}", "${address.hostAddress}:${sinks.udpPort}")
                    .replace("{HOST}", address.hostAddress!!).replace("{PORT_UDP}", sinks.udpPort.toString())
                val (says, http, udp) = run(config, script, sinks)
                if (config == Config.CTL && (http > 0 || udp > 0)) controlReached = true
                lines += listOf(config.name, addressName, attempt.getString("id"), attempt.getString("sink"), http, udp, says.joinToString("|")).joinToString("\t")
            }
        }
        overrideProxy(false)
        lines += "control reached a sink: $controlReached"
        out.writeText(lines.joinToString("\n") + "\n")
        lines.forEach { android.util.Log.i("PageSpike", it) }
        check(controlReached) { "the control reached no sink: the sinks measure nothing" }
    }
}
