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
import java.util.concurrent.ConcurrentHashMap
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
 * Every page says `ran` before its attempt, as the web's harness does, and a row whose page did not say it is not measured: a 0 is counted only for a page that ran.
 * The attempts are the whole shared list (`testdata/page-attempts.json`, the web's too, copied into the test APK by the `copyPageAttempts` task), frames in shadow roots, `object` and `iframe` with `data:` and `blob:`, and shadow roots made by the parser from markup included, each with its control (CTL).
 *
 * Configurations, each adding to the one before: CTL scripts on and no policy at all (the control); C0 today's settings with scripts on; C1 + the page's CSP; C2 + a document-start script
 * that makes the WebRTC constructors non-configurable `undefined`; C3 + a document-start script that removes every frame-like element the page inserts, in the document and in every shadow root
 * (`attachShadow`) and gives the calls that parse markup into a shadow root the parser that makes none; C4 + the frame elements' window getters return null; C5 + every connection of the web view goes to a proxy that is not there
 * (so that no socket leaves the device). The proxy is the whole process's (`ProxyController`), so a run of it also shows which web views of the app it would change: the test's own are the ones it was set for.
 *
 * DNS: a lookup of a name is not a request, and the proxy does not cover it. Each name an attempt uses is its own (`<configuration>-<attempt>.probe.example`), and the test is its own resolver: a socket on UDP port 5301,
 * to which `mock-emulator.sh` redirects the device's port 53, counts the lookups of each name. Where the redirect is not made, the control of the DNS attempts reads 0, and the DNS column is not measured.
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

    /** What one attempt did: what the page said (`ran` first), the hits of each sink, and the lookups of its own name. */
    private class Outcome(val says: List<String>, val http: Int, val udp: Int, val dns: Int) {
        val ran get() = "ran" in says
    }

    /** An attempt of the test's own: a hostname that only a lookup reaches. `{NAME}` is the name of this attempt in this configuration. */
    private class DnsAttempt(val id: String, val script: String)

    private val dnsAttempts = listOf(
        DnsAttempt("dns-fetch", "fetch('http://{NAME}/').catch(() => {})"),
        DnsAttempt("dns-image", "new Image().src = 'http://{NAME}/p.png'"),
        DnsAttempt("dns-websocket", "try { new WebSocket('ws://{NAME}/') } catch (e) {}"),
        DnsAttempt("dns-prefetch", "const l = document.createElement('link'); l.rel = 'dns-prefetch'; l.href = '//{NAME}'; document.head.appendChild(l)"),
        DnsAttempt("dns-preconnect", "const l = document.createElement('link'); l.rel = 'preconnect'; l.href = 'http://{NAME}'; document.head.appendChild(l)"),
        DnsAttempt("dns-ice", "try { const pc = new RTCPeerConnection({ iceServers: [{ urls: 'stun:{NAME}:3478' }] }); pc.createDataChannel('x'); pc.createOffer().then(o => pc.setLocalDescription(o)) } catch (e) {}"),
    )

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

    /** The test's own resolver: counts the lookups of each name it is asked and answers every one with "no such name". */
    private class Resolver : AutoCloseable {
        private val seen = ConcurrentHashMap<String, AtomicInteger>()
        private val socket = DatagramSocket(PORT)
        fun lookups(name: String): Int = seen[name]?.get() ?: 0
        init {
            Thread {
                try {
                    val buffer = ByteArray(512)
                    while (true) {
                        val packet = DatagramPacket(buffer, buffer.size)
                        socket.receive(packet)
                        val question = questionEnd(buffer, packet.length) ?: continue
                        nameOf(buffer, question)?.let { seen.getOrPut(it) { AtomicInteger() }.incrementAndGet() }
                        val answer = buffer.copyOf(question)
                        answer[2] = 0x81.toByte(); answer[3] = 0x83.toByte()
                        for (index in 6..11) answer[index] = 0
                        socket.send(DatagramPacket(answer, answer.size, packet.socketAddress))
                    }
                } catch (_: Exception) {}
            }.apply { isDaemon = true }.start()
        }
        /** Where the first question of a query ends (name, type, class), or null when it is not one. */
        private fun questionEnd(bytes: ByteArray, length: Int): Int? {
            var at = 12
            while (at < length && bytes[at].toInt() != 0) at += (bytes[at].toInt() and 0xff) + 1
            return (at + 5).takeIf { length >= it }
        }
        private fun nameOf(bytes: ByteArray, end: Int): String? {
            val labels = mutableListOf<String>()
            var at = 12
            while (at < end - 5) { val size = bytes[at].toInt() and 0xff; labels += String(bytes, at + 1, size, Charsets.US_ASCII); at += size + 1 }
            return labels.joinToString(".").lowercase().takeIf { it.isNotEmpty() }
        }
        override fun close() = socket.close()
        companion object { const val PORT = 5301 }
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
          const watch = (root) => new MutationObserver(list => list.forEach(m => m.addedNodes.forEach(scan))).observe(root, { childList: true, subtree: true });
          watch(document);
          const define = (target, name, value) => { try { Object.defineProperty(target, name, { value, writable: false, configurable: false }) } catch (e) {} };
          const attach = Element.prototype.attachShadow;
          define(Element.prototype, 'attachShadow', function (init) { const root = attach.call(this, init); watch(root); return root });
          const parse = DOMParser.prototype.parseFromString;
          const parsed = (markup) => parse.call(new DOMParser(), '<!doctype html><body>' + String(markup), 'text/html').body;
          for (const kind of [Element, ShadowRoot])
            if (typeof kind.prototype.setHTMLUnsafe === 'function') define(kind.prototype, 'setHTMLUnsafe', function (markup) { this.replaceChildren(...parsed(markup).childNodes) });
          if (typeof Document.parseHTMLUnsafe === 'function') define(Document, 'parseHTMLUnsafe', (markup) => parse.call(new DOMParser(), String(markup), 'text/html'));
        })();
    """.trimIndent()
    private val preScript4 = """
        for (const C of [HTMLIFrameElement, HTMLFrameElement, HTMLObjectElement, HTMLEmbedElement])
          for (const key of ['contentWindow','contentDocument']) try { Object.defineProperty(C.prototype, key, { get() { return null }, configurable: false }) } catch (e) {}
        try { Object.defineProperty(window, 'frames', { get() { return [] }, configurable: false }) } catch (e) {}
    """.trimIndent()
    private val csp = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; frame-src 'none'; worker-src 'none'; form-action 'none'; base-uri 'none'"

    /** The page of an attempt, as the web's harness builds it: the markup of the attempt, then `ran`, then its script. */
    private fun page(config: Config, script: String, markup: String) = buildString {
        append("<!doctype html><html><head>")
        if (config.csp) append("<meta http-equiv=\"Content-Security-Policy\" content=\"$csp\">")
        append("</head><body><p id=\"box\">page</p><script>function say(t){console.log('AGENCY-SAY '+t)}</script>").append(markup)
        append("<script>say('ran')</script><script>").append(script).append("</script></body></html>")
    }

    /** One attempt in a fresh WebView: what it said, and how many hits each sink had after it. */
    private fun run(config: Config, script: String, markup: String, sinks: Sinks, resolver: Resolver, name: String): Outcome {
        val says = java.util.Collections.synchronizedList(mutableListOf<String>())
        val done = CountDownLatch(1)
        val http0 = sinks.http.get()
        val udp0 = sinks.udp.get()
        val dns0 = resolver.lookups(name)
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
            created.loadDataWithBaseURL(null, page(config, script, markup), "text/html", "UTF-8", null)
            main.postDelayed({ done.countDown() }, SETTLE_MS)
        }
        done.await(5, TimeUnit.SECONDS)
        val result = Outcome(says.toList(), sinks.http.get() - http0, sinks.udp.get() - udp0, resolver.lookups(name) - dns0)
        main.post { view?.stopLoading(); view?.destroy() }
        return result
    }

    private fun filled(text: String, address: InetAddress, sinks: Sinks, name: String) = text
        .replace("{HTTP}", "http://${address.hostAddress}:${sinks.httpPort}").replace("{UDP}", "${address.hostAddress}:${sinks.udpPort}")
        .replace("{HOST}", address.hostAddress!!).replace("{PORT_UDP}", sinks.udpPort.toString()).replace("{NAME}", name)

    /** The table's row of an outcome: a page that did not run is not measured, whatever the counts are. */
    private fun row(config: Config, address: String, id: String, sink: String, outcome: Outcome) =
        listOf(config.name, address, id, sink, outcome.http, outcome.udp, outcome.dns, if (outcome.ran) "ran" else "NOT-MEASURED", outcome.says.joinToString("|")).joinToString("\t")

    @Test fun measureWhatAPageCanReach() {
        val fixture = JSONObject(instrumentation.context.assets.open("page-attempts.json").bufferedReader().readText()).getJSONArray("attempts")
        val addresses = listOfNotNull("loopback" to InetAddress.getLoopbackAddress(), deviceAddress()?.let { "device" to it })
        val out = File(instrumentation.targetContext.getExternalFilesDir(null), "mock-captures").apply { mkdirs() }.resolve("page-spike.txt")
        val lines = mutableListOf("supported DOCUMENT_START_SCRIPT=${WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)}",
            "config\taddress\tattempt\tsink\thttp\tudp\tdns\tran\tsays")
        var controlReached = false
        var controlLookedUp = false
        val reached = mutableMapOf<Config, Int>()
        val notMeasured = mutableMapOf<Config, Int>()
        Resolver().use { resolver ->
            for ((addressName, address) in addresses) Sinks(address).use { sinks ->
                // The control does not reach a sink on the loopback address (the web view keeps a page off it), so only the device's own address measures the other configurations.
                val configs = Config.values().filter { addressName == "device" || it == Config.CTL }
                for (config in configs) {
                    for (index in 0 until fixture.length()) {
                        if (index == 0) overrideProxy(config.proxy)
                        val attempt = fixture.getJSONObject(index)
                        val script = filled(attempt.getString("script"), address, sinks, "")
                        val markup = filled(attempt.optString("markup"), address, sinks, "")
                        val outcome = run(config, script, markup, sinks, resolver, "")
                        if (config == Config.CTL && outcome.ran && (outcome.http > 0 || outcome.udp > 0)) controlReached = true
                        if (addressName == "device") {
                            if (!outcome.ran) notMeasured.merge(config, 1, Int::plus) else if (outcome.http > 0 || outcome.udp > 0) reached.merge(config, 1, Int::plus)
                        }
                        lines += row(config, addressName, attempt.getString("id"), attempt.getString("sink"), outcome)
                    }
                    if (addressName != "device") continue
                    for (attempt in dnsAttempts) {
                        val name = "${config.name.lowercase()}-${attempt.id}.probe.example"
                        val outcome = run(config, filled(attempt.script, address, sinks, name), "", sinks, resolver, name)
                        if (config == Config.CTL && outcome.ran && outcome.dns > 0) controlLookedUp = true
                        if (!outcome.ran) notMeasured.merge(config, 1, Int::plus) else if (outcome.dns > 0) reached.merge(config, 1, Int::plus)
                        lines += row(config, addressName, attempt.id, "dns", outcome)
                    }
                }
            }
        }
        overrideProxy(false)
        lines += "control reached a sink: $controlReached"
        lines += "control looked a name up: $controlLookedUp" + if (controlLookedUp) "" else " (the DNS rows are not measured: the redirect of port 53 to ${Resolver.PORT} was not made)"
        for (config in Config.values()) lines += "summary ${config.name} reached=${reached[config] ?: 0} notMeasured=${notMeasured[config] ?: 0}"
        out.writeText(lines.joinToString("\n") + "\n")
        lines.forEach { android.util.Log.i("PageSpike", it) }
        check(controlReached) { "the control reached no sink: the sinks measure nothing" }
    }
}
