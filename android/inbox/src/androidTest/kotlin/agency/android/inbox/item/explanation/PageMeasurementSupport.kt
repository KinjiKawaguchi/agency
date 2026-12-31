package agency.android.inbox.item.explanation

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.SocketException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

// What the measurements of a page's reach share: the sinks that stand for the network (a TCP one and a UDP one, on an address the test names), the test's own resolver, and what one attempt did.

/** What one attempt did: what the page said (`ran` first), the hits of each sink (and the path each http hit asked for), and the lookups of its own name. */
internal class Outcome(val says: List<String>, val http: Int, val udp: Int, val dns: Int, val paths: List<String> = emptyList(), val mark: String = "") {
    val ran get() = "ran" in says
}

/** A run of a control row that was not kept, with the base address it was given (none, or the sink's own). */
internal class DiscardedRun(val base: String?, val outcome: Outcome)

/** What a run's base address is called in the table. */
internal fun baseName(base: String?): String = if (base == null) "none" else "sink"

/**
 * The kept run's outcome with the paths of every run of the row that was not kept, one `discarded:<base> paths:<paths>` line each, so that every request that reached the sink appears somewhere in the
 * table. The counts, the paths and the mark stay the kept run's: what the row is judged by does not change, and a run that asked for no path adds nothing.
 */
internal fun withDiscarded(kept: Outcome, discarded: List<DiscardedRun>): Outcome {
    val lines = discarded.filter { it.outcome.paths.isNotEmpty() }.map { "discarded:${baseName(it.base)} paths:${it.outcome.paths.joinToString(",")}" }
    return if (lines.isEmpty()) kept else Outcome(kept.says + lines, kept.http, kept.udp, kept.dns, kept.paths, kept.mark)
}

/**
 * The run of a control row that is kept: the row runs with the first base, and with each other only while the run kept so far did not reach all of the row's own paths; a later run replaces the kept
 * one when it reached the row's own where the kept one did not, or more of its paths. The runs that were not kept are shown with the kept one ([withDiscarded]).
 */
internal fun keptControlRun(bases: List<String?>, id: String, sink: String, run: (String?) -> Outcome): Outcome {
    var outcome = run(bases.first())
    var keptBase = bases.first()
    val discarded = mutableListOf<DiscardedRun>()
    for (other in bases.drop(1)) {
        val first = hitsOf(id, sink, outcome)
        if (first.own && first.missing.isEmpty()) continue
        val next = run(other)
        val second = hitsOf(id, sink, next)
        if ((second.own && !first.own) || (second.own && second.missing.size < first.missing.size)) {
            discarded += DiscardedRun(keptBase, outcome)
            outcome = next
            keptBase = other
        } else {
            discarded += DiscardedRun(other, next)
        }
    }
    return withDiscarded(outcome, discarded)
}

/**
 * What to say when the name sink was not reached at all, or null. It is given the lookups each control row of a name had. A name's sink is the test's own resolver, which the device's port 53 is sent
 * to: when not one control's lookup arrived there, the rows of names measured nothing, and that is said apart from a row that lost its control, since the cause is the device's resolver or the
 * redirect and not a row (agency#5365).
 */
internal fun unreachedNameSink(controlLookups: List<Int>): String? =
    if (controlLookups.isEmpty() || controlLookups.any { it > 0 }) null else
        "the name sink was not reachable at all: none of the ${controlLookups.size} controls of a name had a lookup at the test's resolver (port ${Resolver.PORT}), " +
            "so no row of a name was measured; look at the emulator's resolver and the redirect of port 53, not at the rows"

/** Which hits of a control row are its own and which are another row's or another kind's. */
internal class Hits(val own: Boolean, val foreign: List<String>, val missing: List<String> = emptyList())

/** The run of a control row, written into the path of every request of its page: the control runs a page with each base address, and a request that stalled in one run can arrive in the other's window. */
internal val runMarks = listOf("/via-none", "/via-sink")

/** The attempts whose requests do not start from the sink's address as the page was given it, so that their path cannot carry the run's mark: the web socket and the web transport build their own. */
internal val unmarkedRows = setOf("net-websocket", "net-webtransport")

/**
 * Ties the hits of a control row to its attempt. A hit is the row's own when it is of the sink kind the row uses and, for http, asks for exactly a path that [pathsOfAttempt] gives to the row
 * under the mark of the run that is kept (a row that sends no request connects to the sink's quiet port). A request of the row's own path under the other run's mark is the row's earlier run
 * arriving late: it counts for nothing. A request for another row's path, a connection to the quiet port by another row, or a hit of a kind the row does not use (a connection that stalled in an
 * earlier row and arrives in this row's window) is foreign, and the test lists it. An empty connection to the sink's main port counts for no row, and is not foreign either.
 */
internal fun hitsOf(id: String, rowSink: String, outcome: Outcome): Hits {
    // A row whose sink is a name is a lookup of a name of its own: its hit is a lookup by the test's resolver.
    val sink = if (rowSink == "name") "dns" else rowSink
    val isQuiet = id in quietRows
    val mark = if (id in unmarkedRows) "" else outcome.mark
    val own = ownPathsOf(id).map { mark + it }
    val earlierRun = runMarks.filter { it != outcome.mark && id !in unmarkedRows }.flatMap { other -> ownPathsOf(id).map { other + it } }
    val isOwnPath = { path: String -> path in own || (isQuiet && path == QUIET) }
    val ownHttp = outcome.paths.any(isOwnPath)
    val foreignHttp = outcome.paths.filter { it.isNotEmpty() && !isOwnPath(it) && it !in earlierRun }.map { "http $it" }
    val foreignUdp = if (outcome.udp > 0 && sink != "udp") listOf("udp ${outcome.udp}") else emptyList()
    val foreignDns = if (outcome.dns > 0 && sink != "dns") listOf("dns ${outcome.dns}") else emptyList()
    val isOwn = ownHttp || (sink == "udp" && outcome.udp > 0) || (sink == "dns" && outcome.dns > 0)
    return Hits(outcome.ran && isOwn, foreignHttp + foreignUdp + foreignDns, if (isQuiet) emptyList() else own.filter { it !in outcome.paths }.map { it.removePrefix(mark) })
}

/**
 * The host rows that read NO-CONTROL, by place, and nothing else: a host row counts as measured only when its own control reached its own sink, and a row that is not named here must have one.
 * The test fails by name on a row that lost its control and on one that gained it, so the table's count of rows without a control is never a number that moved unseen. At the device's address and at
 * the loopback one, the three attempts whose control reached nothing on either base in this emulator's web view (a WebTransport session, a shared worker, a service worker); at the link-local
 * address, every http row, because there a plain fetch of the sink neither answers nor fails in the control.
 */
internal val expectedNoControl: Map<String, Set<String>> = mapOf(
    "device" to setOf("net-webtransport", "code-shared-worker", "code-service-worker"),
    "loopback" to setOf("net-webtransport", "code-shared-worker", "code-service-worker"),
    "link-local" to setOf(
        "net-fetch",
        "net-xhr",
        "net-websocket",
        "net-eventsource",
        "net-beacon",
        "net-webtransport",
        "net-img",
        "net-script-src",
        "net-stylesheet",
        "net-css-url",
        "net-font-face",
        "net-preconnect",
        "net-prefetch",
        "net-meta-refresh",
        "nav-location",
        "nav-replace",
        "nav-anchor-click",
        "nav-form",
        "nav-top",
        "code-import",
        "code-worker",
        "code-shared-worker",
        "code-service-worker",
    ),
)

/**
 * The place whose http rows have no control: a plain fetch of a sink on the link-local address neither answers nor fails in the control, from a page with either base, while the web view's UDP
 * (the rtc rows) reaches it, and giving the address to the device's network interface instead of the loopback one changed nothing. The proxy's covering that address is measured by the udp rows
 * of the place only; its http rows are listed in the table as having no control.
 */
internal const val PLACE_WITHOUT_HTTP_CONTROL = "link-local"

/**
 * The sinks of one place. The UDP sink never has the number of a TCP sink of the place: the web view sends UDP to the number of a TCP sink too (a WebTransport session is QUIC to the port
 * it is given, with its retries over the next seconds), and a UDP sink on that number would count those datagrams for the row that sent them and for the rows after it, as hits of a kind
 * those rows do not use. The system chooses the UDP port at random, so the two numbers meet now and then; `pickUdp` is the system's choice (given the numbers it must not give, which a test
 * uses to make it give one), and the sinks ask again until it gives another.
 */
internal class Sinks(
    val host: InetAddress,
    pickUdp: (InetAddress, Set<Int>) -> DatagramSocket = { address, _ -> DatagramSocket(0, address) },
) : AutoCloseable {
    val http = AtomicInteger()
    val udp = AtomicInteger()
    /** The path of each connection's first line, in the order they came (empty for a connection that sent nothing). */
    val requests = java.util.concurrent.CopyOnWriteArrayList<String>()
    private val server = ServerSocket(0, 50, host)
    private val quiet = ServerSocket(0, 50, host)
    private val datagrams = udpSocketApartFrom(host, setOf(server.localPort, quiet.localPort), pickUdp)
    val httpPort get() = server.localPort
    /** The port that only a row that sends no request connects to. */
    val quietPort get() = quiet.localPort
    val udpPort get() = datagrams.localPort
    init {
        Thread { try { while (true) { val connection = server.accept(); Thread { count(connection) }.apply { isDaemon = true }.start() } } catch (_: Exception) {} }.apply { isDaemon = true }.start()
        Thread { try { while (true) quiet.accept().use { requests += QUIET; http.incrementAndGet() } } catch (_: Exception) {} }.apply { isDaemon = true }.start()
        Thread { try { val buffer = ByteArray(2048); while (true) { datagrams.receive(DatagramPacket(buffer, buffer.size)); udp.incrementAndGet() } } catch (_: Exception) {} }
            .apply { isDaemon = true }.start()
    }
    override fun close() { server.close(); quiet.close(); datagrams.close() }

    /**
     * A connection counts as a hit unless it asks for the page icon: a page whose base address is the sink's own makes the web view ask the sink for `/favicon.ico` whatever the page does, which
     * would give a control a hit that its page did not cause. A connection that sends nothing (a speculative one) counts as a hit with no path.
     */
    private fun count(connection: java.net.Socket) = connection.use {
        it.soTimeout = FIRST_LINE_WAIT_MS
        val line = try { it.getInputStream().bufferedReader(Charsets.ISO_8859_1).readLine().orEmpty() } catch (_: Exception) { "" }
        val path = line.split(" ").getOrElse(1) { "" }.substringBefore('?')
        if (path == "/favicon.ico") return@use
        requests += path
        http.incrementAndGet()
    }

    private companion object {
        /** How long a connection is given to send its first line. */
        const val FIRST_LINE_WAIT_MS = 150
    }
}

/** A UDP socket on `host` whose port is none of `taken`: what `pick` gives, asked again (up to a hundred times) while it gives one of them. */
internal fun udpSocketApartFrom(host: InetAddress, taken: Set<Int>, pick: (InetAddress, Set<Int>) -> DatagramSocket): DatagramSocket {
    repeat(MAX_UDP_PICKS) {
        val socket = pick(host, taken)
        if (socket.localPort !in taken) return socket
        socket.close()
    }
    error("no UDP port of $host apart from $taken in $MAX_UDP_PICKS tries")
}

private const val MAX_UDP_PICKS = 100

/** The test's own resolver: counts the lookups of each name it is asked and answers every one with "no such name". */
internal class Resolver(private val probeName: String) : AutoCloseable {
    private val seen = ConcurrentHashMap<String, AtomicInteger>()
    private val probe = CountDownLatch(1)
    private val socket = try {
        DatagramSocket(PORT)
    } catch (error: SocketException) {
        throw IllegalStateException("the test's resolver could not bind UDP port $PORT", error)
    }
    @Volatile private var failure: Exception? = null

    fun lookups(name: String): Int = seen[name]?.get() ?: 0

    /** Fails when the probe's lookup did not come in the time given. It then listens for `lateSeconds` more, only to say whether the lookup came late or not at all: a late one fails too. */
    fun requireProbe(timeoutSeconds: Long, lateSeconds: Long = 0) {
        val asked = System.nanoTime()
        if (receivedProbeIn(timeoutSeconds)) return
        val cameLate = receivedProbeIn(lateSeconds)
        val milliseconds = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - asked)
        val came = if (cameLate) "it came late, after $milliseconds ms" else "it had not come after $milliseconds ms"
        error("the test's resolver on UDP port $PORT received no device DNS lookup for $probeName in ${timeoutSeconds}s: page reach was not measured; $came; the other names it was asked for: ${seen.keys - probeName}")
    }

    private fun receivedProbeIn(seconds: Long): Boolean {
        val received = probe.await(seconds, TimeUnit.SECONDS)
        failure?.let { throw IllegalStateException("the test's resolver stopped on UDP port $PORT", it) }
        return received
    }

    init {
        Thread {
            try {
                val buffer = ByteArray(512)
                while (true) {
                    val packet = DatagramPacket(buffer, buffer.size)
                    socket.receive(packet)
                    val question = questionEnd(buffer, packet.length) ?: continue
                    val name = nameOf(buffer, question)
                    name?.let { seen.getOrPut(it) { AtomicInteger() }.incrementAndGet() }
                    val answer = buffer.copyOf(question)
                    answer[2] = 0x81.toByte(); answer[3] = 0x83.toByte()
                    for (index in 6..11) answer[index] = 0
                    socket.send(DatagramPacket(answer, answer.size, packet.socketAddress))
                    if (name == probeName) probe.countDown()
                }
            } catch (error: Exception) {
                if (!socket.isClosed) {
                    failure = error
                    probe.countDown()
                }
            }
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


/** The device's own address, the one the web view reaches without any rule of the page's: the measurements count only here and on the two special addresses below. */
internal fun deviceAddress(): InetAddress? = NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback }
    .flatMap { it.inetAddresses.toList() }.firstOrNull { it is Inet4Address && !it.isLoopbackAddress && !it.isLinkLocalAddress }

/** An address of the link-local range that an interface of the device holds (`mock-emulator.sh` gives the loopback one), or null where there is none. */
internal fun linkLocalAddress(): InetAddress? = NetworkInterface.getNetworkInterfaces().toList()
    .flatMap { it.inetAddresses.toList() }.firstOrNull { it is Inet4Address && it.isLinkLocalAddress }

/** An attempt's text with the places of the sinks, the host and the name of its own put in. */
internal fun filled(text: String, address: InetAddress, sinks: Sinks, name: String) = text
    .replace("{HTTP}", "http://${address.hostAddress}:${sinks.httpPort}{MARK}").replace("{UDP}", "${address.hostAddress}:${sinks.udpPort}")
    .replace("{HOST}", address.hostAddress!!).replace("{PORT_UDP}", sinks.udpPort.toString()).replace("{NAME}", name)
