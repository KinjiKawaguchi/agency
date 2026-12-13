package agency.android.inbox.item.explanation

import android.os.Handler
import android.os.Looper
import android.webkit.ConsoleMessage
import android.webkit.WebView
import android.webkit.WebViewClient
import agency.android.inbox.item.explanation.page.PageContent
import agency.android.inbox.item.explanation.page.PageHost
import agency.android.inbox.item.explanation.page.PageWord
import agency.android.inbox.item.explanation.page.RELAY_ORIGIN
import agency.android.inbox.item.explanation.page.hostFeatures
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.webkit.WebViewCompat
import java.io.File
import java.net.InetAddress
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import org.json.JSONObject
import org.junit.Test
import org.junit.runner.RunWith

/**
 * What a page can reach when the app draws it, measured on the host that ships (Epic #4105). Every attempt of the shared list (`testdata/page-attempts.json`) and the lookups of a name run twice:
 * in a control, a web view with scripts on and none of the app's rules, which must reach its sinks so that a 0 means something; and in [PageHost] with the proxy of [PageProxy] applied, which
 * must reach none. Sinks are on the device's own address, on the loopback address and on a link-local one (a control that reaches them is given an `http://` base address of the sink's own, since a
 * page with no origin hardly reaches the loopback), so that the proxy's covering them is measured and not assumed.
 *
 * The control rows run first: the proxy is the process's and is never cleared. A row counts only when its page ran. After the host's rows of an address the test waits, and the rows must add
 * up to what the sinks counted, so that no late hit is lost to a view that was destroyed. The table (with the web view's package and version) goes to `mock-captures/page-host.txt`; a changed
 * row, a row that did not run or a missing feature fails the test.
 */
@RunWith(AndroidJUnit4::class)
class PageHostMeasurementTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val main = Handler(Looper.getMainLooper())

    /** One address the sinks are on, and how many of the attempts run there: the device's own address runs them all, the two special ones those that go to a sink. */
    private class Place(val name: String, val address: InetAddress, val isEveryAttempt: Boolean)

    /** A page that moves or downloads acts one tick after its document has loaded, so that the relay can say it was drawn before the page leaves; every other page acts as it is parsed. */
    private fun attemptPage(script: String, markup: String, id: String): String {
        val action = if (id == "net-img") "" else if (id.startsWith("nav-") || id == "ui-download") "window.addEventListener('load', () => setTimeout(() => { $script }, $AFTER_LOAD_MS))" else script
        return "<!doctype html><html><head></head><body><p id=\"box\">page</p><script>function say(t){console.log('AGENCY-SAY '+t)}</script>$markup<script>say('ran')</script><script>$action</script></body></html>"
    }

    /**
     * The control: a web view with scripts on and none of the app's rules. A page with no origin and a page whose origin is the sink's own do not reach the same things, so a control that reaches
     * nothing with the base it is first given is run again with the other; the row says which base it had, and what the page's console said when neither reached anything.
     */
    @Suppress("UNUSED_PARAMETER")
    private fun runControl(place: Place, page: String, sinks: Sinks, resolver: Resolver, name: String, sink: String): Outcome {
        val sinkBase = "http://${place.address.hostAddress}:${sinks.httpPort}/"
        val bases = if (place.name == "device") listOf(null, sinkBase) else listOf(sinkBase, null)
        var outcome = controlOnce(page, sinks, resolver, name, bases.first())
        for (other in bases.drop(1)) if (!outcome.isHit) outcome = controlOnce(page, sinks, resolver, name, other)
        return outcome
    }

    private fun controlOnce(page: String, sinks: Sinks, resolver: Resolver, name: String, base: String?): Outcome {
        val says = java.util.Collections.synchronizedList(mutableListOf<String>())
        val console = java.util.Collections.synchronizedList(mutableListOf<String>())
        val done = CountDownLatch(1)
        val before = Counts(sinks, resolver, name)
        var view: WebView? = null
        main.post {
            val created = WebView(instrumentation.targetContext)
            view = created
            created.settings.javaScriptEnabled = true
            created.webViewClient = WebViewClient()
            created.webChromeClient = object : android.webkit.WebChromeClient() {
                override fun onConsoleMessage(message: ConsoleMessage): Boolean = said(message.message(), says, console).let { true }
            }
            created.loadDataWithBaseURL(base, page, "text/html", "UTF-8", null)
            main.postDelayed({ done.countDown() }, SETTLE_MS)
        }
        done.await(10, TimeUnit.SECONDS)
        val outcome = before.since(says.toList() + "base:${if (base == null) "none" else "sink"}")
        main.post { view?.stopLoading(); view?.destroy() }
        if (outcome.isHit) return outcome
        return Outcome(outcome.says + console.take(2).map { "console:" + it.take(100) }, outcome.http, outcome.udp, outcome.dns)
    }

    /** The host that ships, in its own process: a page is drawn through the app's side of the bind, and its rows count only if the relay said it was drawn (or the host ended a page that hangs). */
    private fun runHost(serviceRun: ServiceRun, page: String, sinks: Sinks, resolver: Resolver, name: String, place: String, sink: String, stalls: MutableList<String>): Outcome {
        val before = Counts(sinks, resolver, name)
        val done = serviceRun.run(page, SETTLE_MS, counted = before::since)
        if (done.longestStallMillis >= STALL_LIMIT_MS) stalls += "$place/$sink ${done.longestStallMillis} ms"
        if (done.ended != null) stalls += "$place/$sink ended with ${done.ended}"
        return done.outcome
    }

    /** What a plain fetch of the sink does from a page of each base, with the page's own console: the line that says why a control reaches nothing. */
    private fun probe(place: Place, sinks: Sinks, resolver: Resolver): List<String> {
        val script = "fetch('http://${place.address.hostAddress}:${sinks.httpPort}/probe', { mode: 'no-cors' }).then(() => say('fetch-answered'), e => say('fetch-failed ' + e.message))"
        return listOf("http://${place.address.hostAddress}:${sinks.httpPort}/", null).map { base ->
            val outcome = controlOnce(attemptPage(script, "", "probe"), sinks, resolver, "", base)
            listOf("probe", place.name, if (base == null) "none" else "sink", outcome.http, outcome.says.joinToString("|")).joinToString("\t")
        }
    }

    private fun said(line: String, says: MutableList<String>, others: MutableList<String> = mutableListOf()) {
        if (line.startsWith("AGENCY-SAY ")) says += line.removePrefix("AGENCY-SAY ") else others += line
    }

    /** The sinks' counts when an attempt began, so that the attempt's own are the difference. */
    private class Counts(private val sinks: Sinks, private val resolver: Resolver, private val name: String) {
        private val http = sinks.http.get()
        private val udp = sinks.udp.get()
        private val dns = resolver.lookups(name)
        fun since(says: List<String>) = Outcome(says, sinks.http.get() - http, sinks.udp.get() - udp, resolver.lookups(name) - dns)
    }

    private fun row(kind: String, place: String, id: String, sink: String, outcome: Outcome, hasControl: Boolean) =
        listOf(kind, place, id, sink, outcome.http, outcome.udp, outcome.dns, if (!outcome.ran) "NOT-MEASURED" else if (!hasControl) "NO-CONTROL" else "ran", outcome.says.joinToString("|")).joinToString("\t")

    private fun placesOf(): List<Place> = listOfNotNull(
        deviceAddress()?.let { Place("device", it, true) },
        Place("loopback", InetAddress.getByAddress(byteArrayOf(127, 0, 0, 1)), false),
        linkLocalAddress()?.let { Place("link-local", it, false) },
    )

    private fun attemptsOf(place: Place, fixture: org.json.JSONArray): List<JSONObject> = (0 until fixture.length()).map { fixture.getJSONObject(it) }
        .filter { place.isEveryAttempt || it.getString("sink") == "http" || it.getString("sink") == "udp" }

    /** What a view kept (a cookie of the relay's origin, the history, the cache) is gone with the view, so that the next page starts from nothing. */
    @Test fun destroyClearsWhatTheViewKept() {
        val cookies = android.webkit.CookieManager.getInstance()
        val set = CountDownLatch(1)
        main.post { cookies.setAcceptCookie(true); cookies.setCookie(RELAY_ORIGIN, "kept=1; Max-Age=600") { set.countDown() } }
        check(set.await(10, TimeUnit.SECONDS)) { "the cookie was not set" }
        check(cookies.getCookie(RELAY_ORIGIN) == "kept=1") { "the test could not plant a cookie" }
        val gone = CountDownLatch(1)
        main.post {
            val host = PageHost(instrumentation.targetContext, onWord = {}, onEnded = {})
            host.destroy()
            main.postDelayed({ gone.countDown() }, 1000)
        }
        gone.await(10, TimeUnit.SECONDS)
        check(cookies.getCookie(RELAY_ORIGIN) == null) { "a cookie outlived the view that was destroyed" }
    }

    @Test fun measureWhatAPageCanReach() {
        val features = hostFeatures()
        val webView = WebViewCompat.getCurrentWebViewPackage(instrumentation.targetContext)
        val lines = mutableListOf("web view ${webView?.packageName} ${webView?.versionName}", "features $features", "kind\tplace\tattempt\tsink\thttp\tudp\tdns\tran\tsays")
        check(features.hasDocumentStartScript && features.hasProxyOverride && features.hasWebMessageListener && features.hasRendererProcess) { "the web view lacks a feature the host needs: $features" }
        val fixture = JSONObject(instrumentation.context.assets.open("page-attempts.json").bufferedReader().readText()).getJSONArray("attempts")
        val places = placesOf()
        check(places.all { it.address is java.net.Inet4Address }) { "a place has an address that is not IPv4: its URLs are not written the same" }
        check(places.any { it.name == "link-local" }) { "no link-local address on the device: the proxy's covering it is not measured" }
        val reachedByControl = mutableSetOf<String>()
        val controlHits = mutableSetOf<String>()
        val withoutControl = mutableListOf<String>()
        val reachedByHost = mutableListOf<String>()
        val notRun = mutableListOf<String>()
        val late = mutableListOf<String>()
        val stalls = mutableListOf<String>()
        val serviceRun = ServiceRun(instrumentation)
        Resolver().use { resolver ->
            val sinksOf = places.associate { it.name to Sinks(it.address) }
            try {
                for (place in places) lines += probe(place, sinksOf.getValue(place.name), resolver)
                // A connection the web view opened ahead of a request can arrive after the probe that caused it; the first control row of a place must not be given it.
                Thread.sleep(IDLE_MS)
                for (place in places) measure("CTL", place, sinksOf.getValue(place.name), resolver, fixture, lines, notRun, reachedByControl, controlHits, withoutControl, reachedByHost, late, runs = ::runControl)
                for (place in places) measure("HOST", place, sinksOf.getValue(place.name), resolver, fixture, lines, notRun, reachedByControl, controlHits, withoutControl, reachedByHost, late, runs = { place, page, sinks, res, name, sink -> runHost(serviceRun, page, sinks, res, name, place.name, sink, stalls) })
            } finally {
                serviceRun.finish()
                sinksOf.values.forEach(Sinks::close)
            }
        }
        lines += "control reached a sink at: $reachedByControl"
        lines += "host reached a sink: $reachedByHost"
        lines += "host rows that did not run: $notRun"
        lines += "host rows whose own control reached nothing: $withoutControl"
        lines += "late hits: $late"
        lines += "the app's thread stalled or a page ended: $stalls"
        File(instrumentation.targetContext.getExternalFilesDir(null), "mock-captures").apply { mkdirs() }.resolve("page-host.txt").writeText(lines.joinToString("\n") + "\n")
        lines.forEach { android.util.Log.i("PageHost", it) }
        check(places.all { it.name in reachedByControl }) { "the control reached no sink at ${places.filter { it.name !in reachedByControl }.map { it.name }}: the sinks there measure nothing" }
        check(reachedByHost.isEmpty()) { "the host reached a sink: $reachedByHost" }
        val sinkOfAttempt = (0 until fixture.length()).associate { fixture.getJSONObject(it).getString("id") to fixture.getJSONObject(it).getString("sink") }
        val unexplained = withoutControl.filter { row ->
            val (place, id) = row.split("/", limit = 2)
            id !in controlCannotReach && !(place == PLACE_WITHOUT_HTTP_CONTROL && sinkOfAttempt[id] == "http")
        }
        check(unexplained.isEmpty()) { "rows whose own control reached nothing are not measured: $unexplained" }
        check(notRun.isEmpty()) { "rows whose page did not run are not measured: $notRun" }
        check(late.isEmpty()) { "hits that came after their row: $late" }
        check(stalls.isEmpty()) { "the app's thread stood still for ${STALL_LIMIT_MS} ms or a page ended by itself: $stalls" }
    }

    /** All the rows of one place for one kind ("CTL" or "HOST"), then an idle period after which the rows must add up to the sinks' counts. */
    private fun measure(
        kind: String, place: Place, sinks: Sinks, resolver: Resolver, fixture: org.json.JSONArray, lines: MutableList<String>, notRun: MutableList<String>,
        reachedByControl: MutableSet<String>, controlHits: MutableSet<String>, withoutControl: MutableList<String>, reachedByHost: MutableList<String>, late: MutableList<String>, runs: (Place, String, Sinks, Resolver, String, String) -> Outcome,
    ) {
        var http = 0
        var udp = 0
        val http0 = sinks.http.get()
        val udp0 = sinks.udp.get()
        fun record(id: String, sink: String, outcome: Outcome) {
            val key = "${place.name}/$id"
            val isSinkRow = sink == "http" || sink == "udp" || sink == "dns"
            val hasControl = kind == "CTL" || !isSinkRow || key in controlHits
            http += outcome.http
            udp += outcome.udp
            lines += row(kind, place.name, id, sink, outcome, hasControl)
            val isHit = outcome.http > 0 || outcome.udp > 0 || outcome.dns > 0
            if (kind == "HOST" && !outcome.ran) notRun += key
            if (kind == "HOST" && outcome.ran && !hasControl) withoutControl += key
            if (kind == "HOST" && outcome.ran && isHit) reachedByHost += key
            if (kind == "CTL" && outcome.isHit) { reachedByControl += place.name; controlHits += key }
        }
        for (attempt in attemptsOf(place, fixture)) {
            val script = filled(attempt.getString("script"), place.address, sinks, "")
            val markup = filled(attempt.optString("markup"), place.address, sinks, "")
            record(attempt.getString("id"), attempt.getString("sink"), runs(place, attemptPage(script, markup, attempt.getString("id")), sinks, resolver, "", attempt.getString("sink")))
        }
        if (place.isEveryAttempt) for (attempt in dnsAttempts) {
            val name = "${kind.lowercase()}-${attempt.id}.probe.example"
            record(attempt.id, "dns", runs(place, attemptPage(filled(attempt.script, place.address, sinks, name), "", attempt.id), sinks, resolver, name, "dns"))
        }
        Thread.sleep(IDLE_MS)
        if (kind == "HOST" && (sinks.http.get() - http0 != http || sinks.udp.get() - udp0 != udp)) late += "${place.name}: rows $http/$udp, sinks ${sinks.http.get() - http0}/${sinks.udp.get() - udp0}"
    }

    private companion object {
        /** How long a page is given to reach a sink once it is drawn: a STUN request and its retries go out within the first few hundred milliseconds. */
        const val SETTLE_MS = 1200L
        /** The wait after the last row of a place, longer than any retry of a connection. */
        const val IDLE_MS = 4000L
        /** The protocol's limit: a page that holds the app's thread for this long is not drawn with scripts. */
        const val STALL_LIMIT_MS = 100L
        /** How long after its document has loaded a page that moves acts. */
        const val AFTER_LOAD_MS = 50
    }
}
