package agency.android.client.talk

import agency.android.client.fixture
import agency.android.client.release
import agency.android.client.node.*
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.concurrent.ConcurrentLinkedQueue
import org.junit.Assert.*
import org.junit.Test

@org.junit.Ignore("#1857: message POST criteria")
class MessagePostHttpCriteriaTest {
    @Test fun actualHttpKeepsAdmissionAtTheHomeAndNeverFollowsEitherRedirect() {
        for (sessionRedirect in listOf(false, true)) withServer { server, address ->
            val calls = ConcurrentLinkedQueue<MessageCall>()
            server.createContext("/") { call ->
                val body = call.requestBody.use { it.reader().readText() }.takeIf { it.isNotEmpty() }
                calls.add(MessageCall(call.requestURI.path, mapOf(
                    "admission" to (call.requestHeaders.getFirst("cf-access-token") ?: ""),
                    "token" to (call.requestHeaders.getFirst("x-agency-token") ?: "")), body))
                when (call.requestURI.path) {
                    "/api/about" -> call.reply(200, """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":["agentMessages"]}""")
                    "/api/me" -> call.reply(200, fixture("me"))
                    "/api/session" -> if (!sessionRedirect) call.reply(200, """{"writeToken":"fixture-write"}""") else call.redirect()
                    "/api/orgs/acme/teams/app/messages" -> call.redirect()
                    else -> call.reply(500, "Unexpected destination")
                }
            }
            server.start()
            val node = NodeClient(AdmittedTransport(HttpNodeTransport(address), "fixture-admission"), release)
            assertEquals(MessageSendResult.SignInRequired, node.conversations().send(messageInput))
            assertFalse(calls.any { it.path == "/redirected" })
            assertTrue(calls.all { it.headers["admission"] == "fixture-admission" })
            val writes = calls.filter { it.body != null }
            assertEquals(if (sessionRedirect) 0 else 1, writes.size)
            writes.forEach {
                assertEquals("{\"message\":$messageDocument}", it.body)
                assertEquals("fixture-write", it.headers["token"])
            }
        }
    }

    @Test fun actualHttpReadsOnlyBoundedDeltaSecondsFromRetryAfter() {
        for ((header, expected) in listOf(null to null, "0" to 0L, "90" to 90L, "3601" to 3600L,
            "-1" to null, "+1" to null, "1.5" to null, "NaN" to null, "Fri, 04 Dec 2026 00:00:00 GMT" to null)) {
            withServer { server, address ->
                server.createContext("/retry") { call ->
                    header?.let { call.responseHeaders.add("Retry-After", it) }
                    call.reply(503, "private node text")
                }
                server.start()
                val response = HttpNodeTransport(address).exchange("/retry", emptyMap(), "{}")
                assertEquals(503, response.status)
                assertEquals(header, expected, response.retryAfterSeconds)
            }
        }
    }
}

private fun withServer(test: (HttpServer, NodeAddress) -> Unit) {
    val server = (4700..4799).firstNotNullOfOrNull { port ->
        runCatching { HttpServer.create(InetSocketAddress("127.0.0.1", port), 0) }.getOrNull()
    } ?: error("No disposable test port available")
    try { test(server, NodeAddress.parse("http://127.0.0.1:${server.address.port}")) }
    finally { server.stop(0) }
}

private fun HttpExchange.redirect() {
    responseHeaders.add("Location", "/redirected")
    reply(302, "private sign-in page")
}

private fun HttpExchange.reply(status: Int, body: String) {
    val bytes = body.encodeToByteArray()
    responseHeaders.add("Content-Type", "application/json")
    sendResponseHeaders(status, bytes.size.toLong())
    responseBody.use { it.write(bytes) }
}
