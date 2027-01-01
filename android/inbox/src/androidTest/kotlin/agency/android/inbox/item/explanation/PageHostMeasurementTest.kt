package agency.android.inbox.item.explanation

import android.os.Handler
import android.os.Looper
import android.util.Log
import android.webkit.ConsoleMessage
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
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
import java.util.UUID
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
 * The control rows run first: the proxy is the process's and is never cleared. A row counts only when its page ran, and a host row whose sink is a request, a datagram or a name counts as
 * measured only when its own control, at the same place, reached the row's own sink (an http row by the row's own path): the others read NO-CONTROL, are listed by place at the end of the
 * table, and are not counted. The test fails on a host hit, a row that did not run, a hit that came late, a place no control reached at all, and a NO-CONTROL row that [expectedNoControl] does
 * not name (or a named one that gained a control). After the host's rows of an address the test waits, and the rows must add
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
        val action = if (id.startsWith("nav-") || id == "ui-download") "window.addEventListener('load', () => setTimeout(() => { $script }, $AFTER_LOAD_MS))" else script
        return "<!doctype html><html><head></head><body><p id=\"box\">page</p><script>function say(t){console.log('AGENCY-SAY '+t)}</script>$markup<script>say('ran')</script><script>$action</script></body></html>"
    }

    /**
     * The control: a web view with scripts on and none of the app's rules. A page with no origin and a page whose origin is the sink's own do not reach the same things, so a control that reaches
     * nothing with the base it is first given is run again with the other; the row says which base it had, and what the page's console said when neither reached anything. The run that is not
     * kept is not lost: its paths are in the row too ([withDiscarded]).
     */
    private fun runControl(place: Place, page: String, sinks: Sinks, resolver: Resolver, name: String, sink: String, id: String): Outcome {
        val sinkBase = "http://${place.address.hostAddress}:${sinks.httpPort}/"
        val bases = if (place.name == "device") listOf(null, sinkBase) else listOf(sinkBase, null)
        val markOf = { base: String? -> if (base == null) runMarks[0] else runMarks[1] }
        return keptControlRun(bases, id, sink) { base -> controlOnce(page.replace("{MARK}", markOf(base)), sinks, resolver, name, base, sink, id, markOf(base)) }
    }

    private fun controlOnce(page: String, sinks: Sinks, resolver: Resolver, name: String, base: String?, sink: String, id: String, mark: String): Outcome {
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
        val outcome = before.since(says.toList() + "base:${baseName(base)}")
        main.post { view?.stopLoading(); view?.destroy() }
        val shown = outcome.says + (if (outcome.paths.isNotEmpty()) listOf("paths:" + outcome.paths.joinToString(",")) else emptyList())
        val marked = Outcome(shown, outcome.http, outcome.udp, outcome.dns, outcome.paths, mark)
        if (hitsOf(id, sink, marked).own) return marked
        return Outcome(shown + console.take(2).map { "console:" + it.take(100) }, outcome.http, outcome.udp, outcome.dns, outcome.paths, mark)
    }

    /** The host that ships, in its own process: a page is drawn through the app's side of the bind, and its rows count only if the relay said it was drawn (or the host ended a page that hangs). */
    private fun runHost(serviceRun: ServiceRun, page: String, sinks: Sinks, resolver: Resolver, name: String, row: String, stalls: MutableList<String>): Outcome {
        val before = Counts(sinks, resolver, name)
        android.util.Log.i("PageHost", "opening $row")
        val done = serviceRun.run(page, SETTLE_MS, counted = before::since)
        done.delay?.let { delay ->
            val detail = "$row $delay"
            android.util.Log.i("PageHost", detail)
            if (delay.stalled) stalls += detail
        }
        if (done.ended != null) stalls += "$row ended with ${done.ended}"
        return done.outcome
    }

    /** What a plain fetch of the sink does from a page of each base, with the page's own console: the line that says why a control reaches nothing. */
    private fun probe(place: Place, sinks: Sinks, resolver: Resolver): List<String> {
        val script = "fetch('http://${place.address.hostAddress}:${sinks.httpPort}/probe', { mode: 'no-cors' }).then(() => say('fetch-answered'), e => say('fetch-failed ' + e.message))"
        return listOf("http://${place.address.hostAddress}:${sinks.httpPort}/", null).map { base ->
            val outcome = controlOnce(attemptPage(script, "", "probe"), sinks, resolver, "", base, "http", "probe", "")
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
        private val requests = sinks.requests.size
        private val dns = resolver.lookups(name)
        fun since(says: List<String>) = Outcome(says, sinks.http.get() - http, sinks.udp.get() - udp, resolver.lookups(name) - dns, sinks.requests.drop(requests))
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
        checkPathTable(fixture)
        val idsOfSink = { sinkName: String -> (0 until fixture.length()).map { fixture.getJSONObject(it) }.filter { it.getString("sink") == sinkName }.map { it.getString("id") }.toSet() }
        check(expectedNoControl.values.flatten().all { it in idsOfSink("http") }) { "an expected NO-CONTROL row is no http row of the shared list: ${expectedNoControl.values.flatten().filter { it !in idsOfSink("http") }}" }
        check(expectedNoControl.getValue(PLACE_WITHOUT_HTTP_CONTROL) == idsOfSink("http")) { "the place without an http control must name every http row of the shared list" }
        val places = placesOf()
        check(places.all { it.address is java.net.Inet4Address }) { "a place has an address that is not IPv4: its URLs are not written the same" }
        check(places.any { it.name == "link-local" }) { "no link-local address on the device: the proxy's covering it is not measured" }
        val found = Findings()
        val stalls = mutableListOf<String>()
        val serviceRun = ServiceRun(instrumentation)
        val readinessName = "ready-${UUID.randomUUID()}.probe.example"
        Resolver(readinessName).use { resolver ->
            proveDeviceLookup(resolver, readinessName)
            lines += "name sink received the device lookup for $readinessName"
            val sinksOf = places.associate { it.name to Sinks(it.address) }
            try {
                // The probes of the place whose http controls reach nothing come last: what they leave stalled must not be given to a row.
                for (place in places.filter { it.name != PLACE_WITHOUT_HTTP_CONTROL }) lines += probe(place, sinksOf.getValue(place.name), resolver)
                // A connection the web view opened ahead of a request can arrive after the probe that caused it; the first control row of a place must not be given it.
                Thread.sleep(IDLE_MS)
                for (place in places) measure("CTL", place, sinksOf.getValue(place.name), resolver, fixture, lines, found, runs = ::runControl)
                for (place in places) measure("HOST", place, sinksOf.getValue(place.name), resolver, fixture, lines, found, runs = { place, page, sinks, res, name, sink, id -> runHost(serviceRun, page.replace("{MARK}", ""), sinks, res, name, "${place.name}/$id/$sink", stalls) })
                for (place in places.filter { it.name == PLACE_WITHOUT_HTTP_CONTROL }) lines += probe(place, sinksOf.getValue(place.name), resolver)
            } finally {
                serviceRun.finish()
                sinksOf.values.forEach(Sinks::close)
            }
        }
        lines += "control reached a sink at: ${found.reachedByControl}"
        lines += "host reached a sink: ${found.reachedByHost}"
        lines += "host rows that did not run: ${found.notRun}"
        lines += "host rows whose own control reached nothing (NO-CONTROL), by place: ${found.withoutControl.groupBy({ it.substringBefore('/') }, { it.substringAfter('/') })}"
        lines += "control rows given a hit that is not theirs: ${found.foreign}"
        lines += "paths of a control row that did not arrive: ${found.missingPaths}"
        lines += "late hits: ${found.late}"
        lines += "the app's thread stalled or a page ended: $stalls"
        lines += "network rows (a sink of http, udp or a name): measured ${found.measured}, no control ${found.withoutControl.size}, host hits ${found.reachedByHost.size}"
        File(instrumentation.targetContext.getExternalFilesDir(null), "mock-captures").apply { mkdirs() }.resolve("page-host.txt").writeText(lines.joinToString("\n") + "\n")
        lines.forEach { android.util.Log.i("PageHost", it) }
        check(places.all { it.name in found.reachedByControl }) { "the control reached no sink at ${places.filter { it.name !in found.reachedByControl }.map { it.name }}: the sinks there measure nothing" }
        check(found.reachedByHost.isEmpty()) { "the host reached a sink: ${found.reachedByHost}" }
        // Before the rows without a control: with no name sink every row of a name is one, and the list of them would not say why.
        unreachedNameSink(found.nameControlLookups)?.let { error(it) }
        check(found.missingPaths.isEmpty()) { "a control row did not send all the paths of its attempt (name them in pathsThatDoNotArrive): ${found.missingPaths}" }
        check(found.foreign.isEmpty()) { "control rows were given hits of another row or another kind: ${found.foreign}" }
        val actualNoControl = found.withoutControl.groupBy({ it.substringBefore('/') }, { it.substringAfter('/') }).mapValues { it.value.toSet() }
        val unexpected = actualNoControl.flatMap { (place, ids) -> (ids - expectedNoControl[place].orEmpty()).map { "$place/$it" } }
        val gainedControl = expectedNoControl.flatMap { (place, ids) -> (ids - actualNoControl[place].orEmpty()).map { "$place/$it" } }
        check(unexpected.isEmpty()) { "host rows with no control of their own that are not the expected ones: $unexpected" }
        check(gainedControl.isEmpty()) { "rows expected to have no control that have one (name them as measured): $gainedControl" }
        check(found.notRun.isEmpty()) { "rows whose page did not run are not measured: ${found.notRun}" }
        check(found.late.isEmpty()) { "hits that came after their row: ${found.late}" }
        check(stalls.isEmpty()) { "the app's thread stood still for ${STALL_LIMIT_MS} ms or a page ended by itself: $stalls" }
    }

    private fun proveDeviceLookup(resolver: Resolver, name: String) {
        Log.i("PageHost", "test resolver bound UDP port ${Resolver.PORT}; asking an unrestricted web view to look up $name")
        var view: WebView? = null
        main.post {
            val created = WebView(instrumentation.targetContext)
            view = created
            created.webViewClient = object : WebViewClient() {
                override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
                    if (request.isForMainFrame) Log.i("PageHost", "web view lookup for $name: ${error.description}")
                }
            }
            created.loadUrl("https://$name/")
        }
        // The resolver returns NXDOMAIN. Only receipt of the exact name establishes readiness.
        try {
            resolver.requireProbe(10, lateSeconds = 20)
        } finally {
            main.post {
                view?.stopLoading()
                view?.destroy()
            }
        }
        Log.i("PageHost", "test resolver received the device lookup for $name")
    }

    /** What the rows found, by place and attempt ("place/id"). */
    private class Findings {
        val reachedByControl = mutableSetOf<String>()
        val controlHits = mutableSetOf<String>()
        val withoutControl = mutableListOf<String>()
        var measured = 0
        val nameControlLookups = mutableListOf<Int>()
        val foreign = mutableListOf<String>()
        val missingPaths = mutableListOf<String>()
        val reachedByHost = mutableListOf<String>()
        val notRun = mutableListOf<String>()
        val late = mutableListOf<String>()
    }

    /**
     * All the rows of one place for one kind ("CTL" or "HOST"), then an idle period after which the rows must add up to the sinks' counts. The control rows of the place whose http controls
     * reach nothing are not run: what they would leave stalled arrives in the windows of the rows after them.
     */
    private fun measure(
        kind: String, place: Place, sinks: Sinks, resolver: Resolver, fixture: org.json.JSONArray, lines: MutableList<String>, found: Findings,
        runs: (Place, String, Sinks, Resolver, String, String, String) -> Outcome,
    ) {
        var http = 0
        var udp = 0
        val http0 = sinks.http.get()
        val udp0 = sinks.udp.get()
        fun record(id: String, sink: String, outcome: Outcome) {
            val key = "${place.name}/$id"
            val isSinkRow = sink == "http" || sink == "udp" || sink == "name"
            val hits = if (kind == "CTL") hitsOf(id, sink, outcome) else Hits(false, emptyList())
            val hasControl = kind == "CTL" || !isSinkRow || key in found.controlHits
            http += outcome.http
            udp += outcome.udp
            lines += row(kind, place.name, id, sink, outcome, hasControl)
            val isHit = outcome.http > 0 || outcome.udp > 0 || outcome.dns > 0
            if (kind == "CTL" && sink == "name") found.nameControlLookups += outcome.dns
            if (kind == "HOST" && !outcome.ran) found.notRun += key
            if (kind == "HOST" && outcome.ran && !hasControl) found.withoutControl += key
            if (kind == "HOST" && outcome.ran && isSinkRow && hasControl) found.measured++
            if (kind == "HOST" && outcome.ran && isHit) found.reachedByHost += key
            if (kind == "CTL" && hits.own) { found.reachedByControl += place.name; found.controlHits += key }
            if (kind == "CTL" && hits.foreign.isNotEmpty()) found.foreign += "$key ${hits.foreign}"
            if (kind == "CTL" && hits.own) found.missingPaths += hits.missing.filter { it !in pathsThatDoNotArrive[key].orEmpty() }.map { "$key $it" }
        }
        for (attempt in attemptsOf(place, fixture)) {
            val id = attempt.getString("id")
            val sink = attempt.getString("sink")
            // A row whose sink is "name" is a lookup of a name of its own, counted by this test's resolver; the other rows have no name.
            val name = if (sink == "name") "${kind.lowercase()}-$id.probe.example" else ""
            val quiet = { text: String -> if (id in quietRows) text.replace(":${sinks.httpPort}", ":${sinks.quietPort}") else text }
            val page = attemptPage(quiet(filled(attempt.getString("script"), place.address, sinks, name)), quiet(filled(attempt.optString("markup"), place.address, sinks, name)), id)
            val isSkipped = kind == "CTL" && place.name == PLACE_WITHOUT_HTTP_CONTROL && sink == "http"
            record(id, sink, if (isSkipped) Outcome(listOf("not run: no http control at this place"), 0, 0, 0) else runs(place, page, sinks, resolver, name, sink, id))
        }
        Thread.sleep(IDLE_MS)
        if (kind == "HOST" && (sinks.http.get() - http0 != http || sinks.udp.get() - udp0 != udp)) found.late += "${place.name}: rows $http/$udp, sinks ${sinks.http.get() - http0}/${sinks.udp.get() - udp0}"
    }

    private companion object {
        /** How long a page is given to reach a sink once it is drawn: a STUN request and its retries go out within the first few hundred milliseconds. */
        const val SETTLE_MS = 1200L
        /** The wait after the last row of a place, longer than any retry of a connection. */
        const val IDLE_MS = 4000L
        /** How long after its document has loaded a page that moves acts. */
        const val AFTER_LOAD_MS = 50
    }
}
