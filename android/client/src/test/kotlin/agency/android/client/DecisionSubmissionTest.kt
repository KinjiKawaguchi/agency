package agency.android.client

import agency.android.client.node.*
import java.time.Instant
import java.util.UUID
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class DecisionSubmissionTest {
    private val document = """{ "body": {"id":"decision-1","org":"acme","team":"app","kind":"answer"}, "signature":"fixture" }"""
    private val input = SignedDecisionSubmission(document, "A \"choice\"", "Yes")
    private val signIn = "sign in again: this sign-in was made with a key the provider does not publish"

    @Test fun staleTokenRefreshKeepsEveryByteAndLogNote() {
        val bodies = mutableListOf<String?>()
        val tokens = List(2) { UUID.randomUUID().toString() }
        var reads = 0
        val client = NodeClient(NodeTransport { path, headers, body ->
            if (path == "/api/session") NodeResponse(200, """{"writeToken":"${tokens[reads++]}"}""")
            else {
                assertEquals("/api/orgs/acme/teams/app/envelopes", path)
                assertEquals(tokens[bodies.size], headers["x-agency-token"])
                assertEquals("android/0.1.0 (1)", headers["x-agency-client"])
                assertEquals("1", headers["x-agency-client-api"])
                bodies.add(body)
                if (bodies.size == 1) NodeResponse(403, """{"error":"missing or wrong write token"}""")
                else NodeResponse(202, """{"outcome":"queued"}""")
            }
        }, release)
        assertEquals(202, client.sendDecision(input).status)
        assertEquals(2, reads)
        assertEquals(listOf(input.body, input.body), bodies)
        assertTrue(input.body.startsWith("{\"envelope\":" + document + ","))
        val body = decode<JsonObject>(input.body)
        assertEquals(setOf("envelope", "title", "choiceLabel"), body.keys)
        assertEquals("A \"choice\"", body.getValue("title").jsonPrimitive.content)
        assertEquals("Yes", body.getValue("choiceLabel").jsonPrimitive.content)
    }

    @Test fun onlyTheExactStaleTokenGetsOneExtraTry() {
        for ((status, reason, expected) in listOf(Triple(403, "missing or wrong write token", 2),
            Triple(403, "missing or wrong write token extra", 1), Triple(500, "missing or wrong write token", 1),
            Triple(401, signIn, 1), Triple(409, "already decided", 1))) {
            var writes = 0
            val client = node { writes++; NodeResponse(status, error(reason)) }
            val reply = client.sendDecision(input)
            assertEquals(status, reply.status)
            assertEquals(reason, reply.reason)
            assertEquals(expected, writes)
        }
    }

    @Test fun sessionSignInAndRefusalNeverSendTheEnvelope() {
        for (status in listOf(302, 401, 403, 503)) {
            val client = NodeClient(NodeTransport { path, _, body ->
                assertEquals("/api/session", path)
                assertNull(body)
                NodeResponse(status, error(signIn))
            }, release)
            val reply = client.sendDecision(input)
            assertEquals(status, reply.status)
            assertEquals(signIn, reply.reason)
        }
    }

    @Test fun aRetryAfterOfWholeSecondsReachesTheReplyAndAnythingElseDoesNot() {
        for ((header, seconds) in listOf("30" to 30L, " 7 " to 7L, "0" to 0L, "3600" to 3600L, null to null, "" to null,
            "-1" to null, "1.5" to null, "Wed, 21 Oct 2026 07:28:00 GMT" to null, "1234567890" to null)) {
            val reply = node { NodeResponse(503, "", header) }.sendDecision(input)
            assertEquals(header.toString(), seconds, reply.retryAfterSeconds)
        }
    }

    @Test fun everySuccessfulStatusIsPreservedWithoutRequiringAnOutcomeBody() {
        for (status in listOf(200, 201, 202, 204, 299)) {
            assertEquals(status, node { NodeResponse(status, "") }.sendDecision(input).status)
        }
    }

    @Test fun onlyAnErrorStringBecomesReaderTextAndDiagnosticStringsContainNoPayload() {
        for (body in listOf("<html>Sign in</html>", "{}", """{"error":{"detail":"private"}}""",
            error("x".repeat(4097)))) {
            val reply = node { NodeResponse(401, body) }.sendDecision(input)
            assertEquals(401, reply.status)
            assertNull(reply.reason)
        }
        val reply = node { NodeResponse(400, error("private note")) }.sendDecision(input)
        assertFalse(reply.toString().contains("private"))
        assertFalse(input.toString().contains("fixture"))
    }

    @Test fun nodeTimeIsRequiredAndMalformedTokensNeverReachThePost() {
        val now = "2026-01-01T12:00:00Z"
        val token = UUID.randomUUID().toString()
        val client = NodeClient(NodeTransport { path, _, _ ->
            assertEquals("/api/session", path)
            NodeResponse(200, """{"writeToken":"$token","now":"$now"}""")
        }, release)
        assertEquals(Instant.parse(now), client.decisionTime())
        for (body in listOf("{}", """{"writeToken":"$token"}""", """{"writeToken":"$token","now":"bad"}""")) {
            expectFailure(Failure.INVALID_RESPONSE) {
                NodeClient(NodeTransport { _, _, _ -> NodeResponse(200, body) }, release).decisionTime()
            }
        }
        for (invalid in listOf("", "has a space", "x".repeat(4097), "\r\n")) {
            val invalidClient = NodeClient(NodeTransport { path, _, _ ->
                assertEquals("/api/session", path)
                NodeResponse(200, buildJsonObject { put("writeToken", invalid) }.toString())
            }, release)
            expectFailure(Failure.INVALID_RESPONSE) { invalidClient.sendDecision(input) }
        }
    }

    @Test fun destinationComesFromTheEnvelopeAndInvalidInputsFailBeforeIo() {
        val judge = SignedDecisionSubmission(document.replace("answer", "judge").replace("acme", "other"))
        assertEquals("/api/orgs/other/teams/app/envelopes", judge.path)
        assertEquals(setOf("envelope"), decode<JsonObject>(judge.body).keys)
        for (bad in listOf(document.replace("acme", "../other"), document.replace("app", "x/y"),
            document.replace("answer", "comment"), document.replace("\"acme\"", "null"), "{}", " ".repeat(65537))) {
            expectFailure(Failure.INVALID_INPUT) { SignedDecisionSubmission(bad) }
        }
        SignedDecisionSubmission(document, "😀".repeat(200))
        expectFailure(Failure.INVALID_INPUT) { SignedDecisionSubmission(document, "😀".repeat(201)) }
        expectFailure(Failure.INVALID_INPUT) { SignedDecisionSubmission(document, choiceLabel = "x".repeat(201)) }
    }

    private fun node(post: () -> NodeResponse): NodeClient {
        val token = UUID.randomUUID().toString()
        return NodeClient(NodeTransport { path, _, _ ->
            if (path == "/api/session") NodeResponse(200, """{"writeToken":"$token"}""") else post()
        }, release)
    }

    private fun error(reason: String): String = buildJsonObject { put("error", reason) }.toString()
}
