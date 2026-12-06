package agency.android.client

import agency.android.client.node.*
import agency.android.client.pairing.*
import agency.android.client.signin.*
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class HttpTransportTest {
    @Test fun signInRedemptionNeverFollowsRedirectsOrSendsAdmissionHeaders() {
        for (status in listOf(301, 302, 303, 307, 308)) withNode { server, _ ->
            val redirected = AtomicInteger()
            val posts = AtomicInteger()
            server.createContext("/app/redeem") { call ->
                assertEquals("POST", call.requestMethod)
                assertNull(call.requestHeaders.getFirst("cf-access-token"))
                assertNull(call.requestHeaders.getFirst("x-agency-token"))
                assertEquals("""{"code":"fixture-code","verifier":"fixture-verifier"}""",
                    call.requestBody.use { it.reader().readText() })
                posts.incrementAndGet()
                call.responseHeaders.add("Location", "/redirected")
                call.reply(status, "fixture private body")
            }
            server.createContext("/redirected") { call ->
                redirected.incrementAndGet()
                call.reply(200, """{"token":"fixture.credential"}""")
            }
            server.start()
            val transport = HttpNodeTransport(NodeAddress.parse("http://127.0.0.1:${server.address.port}"))
            val failure = assertThrows(SignInFailure::class.java) {
                redeem(transport, "fixture-code", "fixture-verifier", release)
            }
            assertEquals(SignInProblem.REJECTED, failure.problem)
            assertEquals(1, posts.get())
            assertEquals(0, redirected.get())
        }
    }

    @Test fun decisionRedirectsPreserveSignInWithoutFollowingTheLocation() {
        for (redirectSession in listOf(false, true)) withNode { server, client ->
            val redirected = AtomicInteger()
            val token = UUID.randomUUID().toString()
            server.createContext("/api/session") { call ->
                if (redirectSession) {
                    call.responseHeaders.add("Location", "/redirected")
                    call.reply(302, "sign-in page")
                } else call.reply(200, """{"writeToken":"$token"}""")
            }
            server.createContext("/api/orgs/acme/teams/app/envelopes") { call ->
                call.responseHeaders.add("Location", "/redirected")
                call.reply(302, "sign-in page")
            }
            server.createContext("/redirected") { call -> redirected.incrementAndGet(); call.reply(200, "") }
            server.start()
            val submission = SignedDecisionSubmission("""{"body":{"kind":"answer","org":"acme","team":"app"}}""")
            val reply = client.sendDecision(submission)
            assertEquals(302, reply.status)
            assertNull(reply.reason)
            assertEquals(0, redirected.get())
        }
    }

    @Test fun theWaitANodeAsksForOnADecisionReachesTheReply() = withNode { server, client ->
        server.createContext("/api/session") { it.reply(200, """{"writeToken":"${UUID.randomUUID()}"}""") }
        server.createContext("/api/orgs/acme/teams/app/envelopes") { call ->
            call.responseHeaders.add("Retry-After", "120")
            call.reply(503, """{"error":"busy"}""")
        }
        server.start()
        val reply = client.sendDecision(SignedDecisionSubmission("""{"body":{"kind":"answer","org":"acme","team":"app"}}"""))
        assertEquals(503, reply.status)
        assertEquals(120L, reply.retryAfterSeconds)
    }

    @Test fun enrollmentPostsTheVerifiedIdentityAndTheCurrentWriteToken() {
        withNode { server, client ->
            val request = decode<DeviceList>(fixture("device-list-p256")).requests.single().copy(custody = "hardware")
            val identity = PairingIdentity(request.publicKey, request.deviceId, request.pairingCode)
            val token = UUID.randomUUID().toString()
            val writes = AtomicInteger()
            server.createContext("/api/about") { it.reply(200, about) }
            server.createContext("/api/session") { it.reply(200, """{"writeToken":"$token"}""") }
            server.createContext("/api/devices/requests") { call ->
                assertEquals("POST", call.requestMethod)
                assertEquals(token, call.requestHeaders.getFirst("x-agency-token"))
                val input = call.requestBody.use { wireJson.parseToJsonElement(it.reader().readText()).jsonObject }
                assertEquals(identity.publicKey, input.getValue("publicKey").jsonPrimitive.content)
                assertEquals("hardware", input.getValue("custody").jsonPrimitive.content)
                writes.incrementAndGet()
                call.reply(200, wireJson.encodeToString(request))
            }
            server.start()
            assertEquals(request, client.requestHardwareDevice("Android", identity))
            assertEquals(1, writes.get())
        }
    }

    @Test fun aLoopbackFixtureNodeServesTheInboxThroughHttp() {
        withNode { server, client ->
            val reads = AtomicInteger()
            server.createContext("/api/") { call ->
                assertEquals("android/0.1.0 (1)", call.requestHeaders.getFirst("x-agency-client"))
                assertEquals("1", call.requestHeaders.getFirst("x-agency-client-api"))
                reads.incrementAndGet()
                call.reply(200, when (call.requestURI.path) {
                    "/api/about" -> about
                    "/api/me" -> fixture("me")
                    "/api/orgs/acme/teams/app/view" -> fixture("team-snapshot-local")
                    "/api/decisions" -> fixture("decision-log")
                    else -> error("Unexpected fixture path")
                })
            }
            server.start()
            assertEquals(listOf("Make a key?", "Ship it?"), client.inbox().requests.map { it.request.title })
            assertEquals(4, reads.get())
        }
    }

    @Test fun redirectTargetsAreNeverRequested() {
        withNode { server, client ->
            val redirected = AtomicInteger()
            server.createContext("/api/about") { call ->
                call.responseHeaders.add("Location", "/redirected")
                call.reply(302, "")
            }
            server.createContext("/redirected") { call -> redirected.incrementAndGet(); call.reply(200, about) }
            server.start()
            expectFailure(Failure.NOT_ADMITTED) { client.about() }
            assertEquals(0, redirected.get())
        }
    }

    @Test fun failedAndOversizedResponsesNeverBecomeSnapshots() {
        withNode { server, client ->
            server.createContext("/api/about") { it.reply(200, about + " ".repeat(4 * 1024 * 1024)) }
            server.start()
            expectFailure(Failure.INVALID_RESPONSE) { client.about() }
        }
        withNode { server, client ->
            val privateText = UUID.randomUUID().toString()
            server.createContext("/api/about") { it.reply(403, """{"error":"$privateText"}""") }
            server.start()
            val failure = assertThrows(NodeFailure::class.java) { client.inbox() }
            assertEquals(Failure.NOT_ADMITTED, failure.reason)
            assertFalse(failure.toString().contains(privateText))
        }
    }
}

private fun withNode(test: (HttpServer, NodeClient) -> Unit) {
    val server = (4700..4799).firstNotNullOfOrNull { port ->
        runCatching { HttpServer.create(InetSocketAddress("127.0.0.1", port), 0) }.getOrNull()
    } ?: error("No disposable test port available")
    try {
        test(server, NodeClient(NodeAddress.parse("http://127.0.0.1:${server.address.port}"), release))
    } finally {
        server.stop(0)
    }
}

private fun HttpExchange.reply(status: Int, body: String) {
    val bytes = body.toByteArray(Charsets.UTF_8)
    responseHeaders.add("Content-Type", "application/json")
    sendResponseHeaders(status, bytes.size.toLong())
    responseBody.use { it.write(bytes) }
}
