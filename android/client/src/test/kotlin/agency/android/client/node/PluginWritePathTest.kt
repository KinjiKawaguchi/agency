package agency.android.client.node

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.*
import org.junit.Test

/** The one path a plugin is attached to and detached from, and the methods PUT and DELETE that are sent to no other. */
class PluginWritePathTest {
    @Test fun thePathIsBuiltFromThreeIdsThatAreCheckedAsPathParts() {
        assertEquals("/api/orgs/acme/units/app/plugins/maintenance", pluginWritePath("acme", "app", "maintenance"))
        for ((org, unit, plugin) in listOf(Triple("..", "app", "p"), Triple("acme", "../app", "p"), Triple("acme", "app", "p/../x"), Triple("acme", "app", "p%2Fx"),
            Triple("acme", "app", "P"), Triple("acme", "app", ""), Triple("acme", "app", "p?x=1"), Triple("a/b", "app", "p"))) {
            assertEquals("$org $unit $plugin", Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { pluginWritePath(org, unit, plugin) }.reason)
        }
    }

    @Test fun onlyThatFormMatchesExactly() {
        assertTrue(isPluginWritePath("/api/orgs/acme/units/app/plugins/maintenance"))
        val others = listOf("/api/orgs/acme/units/app/plugins", "/api/orgs/acme/units/app/plugins/", "/api/orgs/acme/units/app/plugins/maintenance/extra",
            "/api/orgs/acme/units/app/plugins/maintenance?x=1", "/api/orgs/acme/units/app/plugins/maintenance#x", "/api/orgs/acme/units/../plugins/maintenance",
            "/api/orgs/acme/units/app/plugins/..", "/api/orgs/acme/units/app/plugins/%2e%2e", "/api/orgs/acme/units/app%2Fx/plugins/p", "/api/orgs/acme/units/app/plugins/p%2Fq",
            "//evil.example/api/orgs/acme/units/app/plugins/p", "https://evil.example/api/orgs/acme/units/app/plugins/p", "/api/orgs/Acme/units/app/plugins/p",
            "/api/devices/requests", "/api/session", "/api/orgs/acme/teams/app/envelopes", "/api/orgs/acme/units/app/plugins/p\n", " /api/orgs/acme/units/app/plugins/p")
        for (path in others) assertFalse(path, isPluginWritePath(path))
    }

    @Test fun aPutOrADeleteToAnyOtherPathIsRefusedBeforeAnythingIsSent() = withServer { server, transport ->
        val hits = AtomicInteger()
        server.createContext("/") { call -> hits.incrementAndGet(); call.reply(200, "{}") }
        server.start()
        val paths = listOf("/api/devices/requests", "/api/session", "/api/orgs/acme/units/app/plugins", "/api/orgs/acme/units/app/plugins/p/extra", "/api/orgs/acme/units/app/plugins/p?x=1",
            "/api/orgs/acme/units/app/plugins/%2e%2e", "//evil.example/api/orgs/acme/units/app/plugins/p", "/api/orgs/acme/units/../plugins/p", "/")
        for (path in paths) for ((method, body) in listOf(HttpMethod.PUT to "{}", HttpMethod.DELETE to null)) {
            assertEquals("$method $path", Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.send(method, path, emptyMap(), body) }.reason)
        }
        assertEquals(0, hits.get())
    }

    @Test fun aGetOrAPostToAPathThatNamesAnotherHostIsRefusedBeforeAnythingIsSent() = withServer { server, transport ->
        val hits = AtomicInteger()
        server.createContext("/") { call -> hits.incrementAndGet(); call.reply(200, "{}") }
        server.start()
        for (path in listOf("//evil.example/api/about", "api/about", "")) for (body in listOf(null, "{}")) {
            assertEquals("$path $body", Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.exchange(path, emptyMap(), body) }.reason)
        }
        assertEquals(0, hits.get())
    }

    @Test fun aDeleteCarriesNoBodyAndAPutCarriesOne() = withServer { server, transport ->
        val hits = AtomicInteger()
        server.createContext("/") { call -> hits.incrementAndGet(); call.reply(200, "{}") }
        server.start()
        val path = "/api/orgs/acme/units/app/plugins/p"
        assertEquals(Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.send(HttpMethod.DELETE, path, emptyMap(), "{}") }.reason)
        assertEquals(Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.send(HttpMethod.PUT, path, emptyMap(), null) }.reason)
        assertEquals(0, hits.get())
    }

    @Test fun aPutAndADeleteAreSentWithTheirMethodTheirBodyAndTheirHeaders() = withServer { server, transport ->
        val seen = java.util.Collections.synchronizedList(mutableListOf<String>())
        server.createContext("/api/orgs/acme/units/app/plugins/p") { call ->
            val received = String(call.requestBody.readBytes(), Charsets.UTF_8)
            seen += "${call.requestMethod} $received ${call.requestHeaders.getFirst("x-agency-token")}"
            call.reply(if (call.requestMethod == "DELETE") 204 else 200, "{}")
        }
        server.start()
        val path = "/api/orgs/acme/units/app/plugins/p"
        assertEquals(200, transport.send(HttpMethod.PUT, path, mapOf("x-agency-token" to "t1"), """{"everySeconds":3600}""").status)
        assertEquals(204, transport.send(HttpMethod.DELETE, path, mapOf("x-agency-token" to "t2"), null).status)
        assertEquals(listOf("""PUT {"everySeconds":3600} t1""", "DELETE  t2"), seen)
    }

    @Test fun aRedirectIsNotFollowedAndTheTokenGoesNowhereElse() = withServer { server, transport ->
        // The server takes one context for a path: the place a redirect points at is made once, and every status must leave it unvisited.
        val redirected = AtomicInteger()
        server.createContext("/redirected") { call -> redirected.incrementAndGet(); call.reply(200, "") }
        for (status in listOf(301, 302, 303, 307, 308)) {
            server.createContext("/api/orgs/acme/units/app/plugins/p$status") { call -> call.responseHeaders.add("Location", "/redirected"); call.reply(status, "sign-in page") }
            if (status == 301) server.start()
            val path = "/api/orgs/acme/units/app/plugins/p$status"
            assertEquals(status, transport.send(HttpMethod.PUT, path, mapOf("x-agency-token" to "t"), "{}").status)
            assertEquals(status, transport.send(HttpMethod.DELETE, path, mapOf("x-agency-token" to "t"), null).status)
            assertEquals(0, redirected.get())
        }
    }

    @Test fun aTransportThatDoesNotSendThemRefusesBeforeAnythingIsSent() {
        val sent = AtomicInteger()
        val transport = NodeTransport { _, _, _ -> sent.incrementAndGet(); NodeResponse(200, "{}") }
        assertEquals(Failure.REJECTED, assertThrows(NodeFailure::class.java) { transport.send(HttpMethod.PUT, "/api/orgs/acme/units/app/plugins/p", emptyMap(), "{}") }.reason)
        assertEquals(0, sent.get())
        assertEquals(200, transport.send(HttpMethod.POST, "/x", emptyMap(), "{}").status)
    }

    @Test fun theAdmittedTransportSendsItsCredentialWithAPutAndADeleteToo() {
        val seen = mutableListOf<Pair<HttpMethod, Map<String, String>>>()
        val inner = object : NodeTransport {
            override fun exchange(path: String, headers: Map<String, String>, body: String?) = NodeResponse(200, "")
            override fun send(method: HttpMethod, path: String, headers: Map<String, String>, body: String?): NodeResponse { seen += method to headers; return NodeResponse(204, "") }
        }
        val transport = AdmittedTransport(inner, "fixture.token")
        transport.send(HttpMethod.PUT, "/api/orgs/acme/units/app/plugins/p", mapOf("x-agency-token" to "t"), "{}")
        transport.send(HttpMethod.DELETE, "/api/orgs/acme/units/app/plugins/p", emptyMap(), null)
        assertEquals(listOf(HttpMethod.PUT, HttpMethod.DELETE), seen.map { it.first })
        assertTrue(seen.all { it.second["cf-access-token"] == "fixture.token" })
    }
}

private fun withServer(test: (HttpServer, HttpNodeTransport) -> Unit) {
    // A port of its own each time: the JDK keeps a connection to a host and port alive, and the next server on the same port would be sent the first request over a connection that is dead.
    val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    try { test(server, HttpNodeTransport(NodeAddress.parse("http://127.0.0.1:${server.address.port}"))) } finally { server.stop(0) }
}

private fun HttpExchange.reply(status: Int, body: String) {
    val bytes = body.toByteArray(Charsets.UTF_8)
    responseHeaders.add("Content-Type", "application/json")
    if (status == 204) sendResponseHeaders(status, -1) else sendResponseHeaders(status, bytes.size.toLong())
    if (status != 204) responseBody.use { it.write(bytes) } else close()
}
