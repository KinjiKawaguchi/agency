package agency.android.client

import agency.android.client.inbox.explanation.PAGE_LIBRARY_LIMIT_BYTES
import agency.android.client.inbox.explanation.PageLibraryClient
import agency.android.client.node.*
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.*
import org.junit.Test

/** The read of a library a request's page names: the bytes as the node sent them, from the node's own origin, through one query value. */
class PageLibraryRouteTest {
    private val library = "https://unpkg.com/acme@1.0.0/a.js"
    private val bytes = byteArrayOf(0x00, 0x61, 0xC3.toByte(), 0x28, 0xFF.toByte(), 0x0D, 0x0A, 0x7F)

    private fun withServer(test: (HttpServer, NodeTransport) -> Unit) {
        val server = (4800..4899).firstNotNullOfOrNull { port -> runCatching { HttpServer.create(InetSocketAddress("127.0.0.1", port), 0) }.getOrNull() } ?: error("No disposable test port available")
        try {
            test(server, HttpNodeTransport(NodeAddress.parse("http://127.0.0.1:${server.address.port}")))
        } finally {
            server.stop(0)
        }
    }

    private fun HttpExchange.send(status: Int, body: ByteArray) {
        responseHeaders.add("Content-Type", "application/octet-stream")
        sendResponseHeaders(status, if (body.isEmpty()) -1 else body.size.toLong())
        responseBody.use { it.write(body) }
    }

    @Test fun theBytesComeThroughAsTheNodeSentThemWithTheHeadersOfARead() = withServer { server, transport ->
        var method = ""; var accept: String? = null; var token: String? = null; var client: String? = null; var rawQuery: String? = null; var path = ""
        server.createContext("/") { call ->
            method = call.requestMethod; accept = call.requestHeaders.getFirst("Accept"); token = call.requestHeaders.getFirst("cf-access-token")
            client = call.requestHeaders.getFirst("x-agency-client"); rawQuery = call.requestURI.rawQuery; path = call.requestURI.path
            call.send(200, bytes)
        }
        server.start()
        val admitted = AdmittedTransport(transport, "fixture.credential")
        val answer = admitted.bytes("/api/page-libs?url=" + java.net.URLEncoder.encode(library, Charsets.UTF_8), mapOf("x-agency-client" to "fixture"), PAGE_LIBRARY_LIMIT_BYTES)
        assertEquals(200, answer.status)
        assertArrayEquals(bytes, answer.body)
        assertEquals("GET", method); assertEquals("application/octet-stream", accept)
        assertEquals("fixture.credential", token); assertEquals("fixture", client)
        assertEquals("/api/page-libs", path)
        assertEquals("url=https%3A%2F%2Funpkg.com%2Facme%401.0.0%2Fa.js", rawQuery)
    }

    @Test fun aBodyOfTheLimitIsReadAndOneByteMoreIsAFailureNotAShorterBody() = withServer { server, transport ->
        server.createContext("/ok") { it.send(200, ByteArray(1000) { 1 }) }
        server.createContext("/over") { it.send(200, ByteArray(1001) { 1 }) }
        server.start()
        assertEquals(1000, transport.bytes("/ok", emptyMap(), 1000).body.size)
        assertEquals(Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { transport.bytes("/over", emptyMap(), 1000) }.reason)
        assertEquals(4 * 1024 * 1024, PAGE_LIBRARY_LIMIT_BYTES)
    }

    @Test fun aRedirectIsNotFollowedAndItsBodyIsNotRead() = withServer { server, transport ->
        val followed = AtomicInteger()
        server.createContext("/api/page-libs") { call -> call.responseHeaders.add("Location", "/elsewhere"); call.send(302, "sign-in page".toByteArray()) }
        server.createContext("/elsewhere") { call -> followed.incrementAndGet(); call.send(200, bytes) }
        server.start()
        val answer = transport.bytes("/api/page-libs?url=x", emptyMap(), 1000)
        assertEquals(302, answer.status)
        assertEquals(0, answer.body.size)
        assertEquals(0, followed.get())
    }

    @Test fun aStatusThatIsNotASuccessGivesNoBytes() = withServer { server, transport ->
        for (status in listOf(400, 403, 404, 429, 502)) server.createContext("/s$status") { it.send(status, "refused".toByteArray()) }
        server.start()
        for (status in listOf(400, 403, 404, 429, 502)) {
            val answer = transport.bytes("/s$status", emptyMap(), 1000)
            assertEquals(status, answer.status); assertEquals(0, answer.body.size)
        }
    }

    @Test fun aTransportThatDoesNotReadBytesRefusesAndNeverReadsTheTextAsThem() {
        val textOnly = NodeTransport { _, _, _ -> NodeResponse(200, "text") }
        assertEquals(Failure.REJECTED, assertThrows(NodeFailure::class.java) { textOnly.bytes("/api/page-libs?url=x", emptyMap(), 10) }.reason)
        assertEquals(Failure.REJECTED, assertThrows(NodeFailure::class.java) { AdmittedTransport(textOnly, "fixture.credential").bytes("/api/page-libs?url=x", emptyMap(), 10) }.reason)
    }

    @Test fun aPathThatIsNotOfTheNodesOwnOriginIsRefusedBeforeAConnection() {
        val transport = HttpNodeTransport(NodeAddress.parse("http://127.0.0.1:1"))
        for (path in listOf("//evil.test/x", "http://evil.test/x", "api/page-libs", "")) {
            assertEquals(path, Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.bytes(path, emptyMap(), 10) }.reason)
        }
    }

    // The address is one value of one query: whatever it holds, it cannot make a second key, a fragment, another path or another origin.
    @Test fun anAddressWithQueryAndFragmentCharactersIsOneValueAndTheRequestGoesToTheNodeOnly() = withServer { server, transport ->
        val paths = mutableListOf<String>(); val queries = mutableListOf<String?>(); val hosts = mutableListOf<String?>()
        server.createContext("/") { call -> paths += call.requestURI.path; queries += call.requestURI.rawQuery; hosts += call.requestHeaders.getFirst("Host"); call.send(200, bytes) }
        server.start()
        val client = PageLibraryClient { path -> transport.bytes(path, emptyMap(), 1000) }
        val addresses = listOf("https://other.test/a.js?x=1&url=https://evil.test/b.js#frag", "a&b#c%d+e f=g?h", "//evil.test/x", "https://evil.test:9/%2e%2e/a.js", "a\nb\r\nHost: evil.test", "é ")
        for (address in addresses) {
            assertArrayEquals(address, bytes, client.bytesOf(address))
        }
        assertEquals(addresses.size, paths.size)
        assertTrue(paths.all { it == "/api/page-libs" })
        assertTrue(hosts.all { it == "127.0.0.1:${server.address.port}" })
        for ((address, query) in addresses.zip(queries)) {
            assertTrue(address, query!!.startsWith("url="))
            assertTrue(address, query.drop(4).none { it in "&#= ?/\n\r" })
            assertEquals(address, address, java.net.URLDecoder.decode(query.drop(4), Charsets.UTF_8))
            assertEquals(address, 1, query.count { it == '=' })
        }
    }

    @Test fun onlyAnAnswerOf200GivesALibraryAndAnyOtherStatusGivesNone() {
        val seen = mutableListOf<String>()
        for (status in listOf(200, 201, 204, 206, 301, 400, 404, 429, 502)) {
            val client = PageLibraryClient { path -> seen += path; NodeBytes(status, bytes) }
            if (status == 200) assertArrayEquals(bytes, client.bytesOf(library)) else assertNull(status.toString(), client.bytesOf(library))
        }
        assertTrue(seen.all { it == "/api/page-libs?url=https%3A%2F%2Funpkg.com%2Facme%401.0.0%2Fa.js" })
    }

    @Test fun theClientIsGivenOnlyByANodeThatListsTheCapability() {
        fun nodeClient(capabilities: String): NodeClient {
            val transport = object : NodeTransport {
                override fun exchange(path: String, headers: Map<String, String>, body: String?) =
                    NodeResponse(200, if (path == "/api/about") about.replace("deviceCustody", capabilities) else error("no other read"))
                override fun bytes(path: String, headers: Map<String, String>, most: Int) = NodeBytes(200, bytes).also {
                    assertEquals(PAGE_LIBRARY_LIMIT_BYTES, most); assertTrue(headers.containsKey("x-agency-client"))
                }
            }
            return NodeClient(transport, release)
        }
        assertNull(nodeClient("richRequests").pageLibraries())
        assertNull(nodeClient("deviceCustody").pageLibraries())
        assertArrayEquals(bytes, nodeClient("richRequests\",\"requestPages").pageLibraries()!!.bytesOf(library))
    }
}
