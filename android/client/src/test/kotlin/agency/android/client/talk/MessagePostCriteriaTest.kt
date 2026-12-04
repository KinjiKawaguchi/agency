package agency.android.client.talk

import agency.android.client.expectFailure
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

@org.junit.Ignore("#1857: message POST criteria")
class MessagePostCriteriaTest {
    @Test fun signedBytesAndDestinationSurviveExactlyOneStaleTokenRenewal() {
        val node = MessageNode(post = { if (it == 1) NodeResponse(403, errorBody("missing or wrong write token")) else NodeResponse(202, "") })
        assertEquals(MessageSendResult.Accepted, node.open().send(messageInput))
        val writes = node.calls.filter { it.body != null }
        assertEquals(2, writes.size)
        for ((index, call) in writes.withIndex()) {
            assertEquals("/api/orgs/acme/teams/app/messages", call.path)
            assertEquals("{\"message\":$messageDocument}", call.body)
            assertEquals("fixture-token-${index + 1}", call.headers["x-agency-token"])
            assertEquals("android/0.1.0 (1)", call.headers["x-agency-client"])
            assertEquals("1", call.headers["x-agency-client-api"])
        }
        assertEquals(2, node.calls.count { it.path == "/api/session" })
    }

    @Test fun missingCapabilityGuestAndDifferentAccountCannotStartAWrite() {
        assertEquals(MessageSendResult.Accepted, MessageNode().open().send(messageInput))
        for ((node, problem) in listOf(MessageNode(capabilities = emptyList()) to Failure.UPDATE_NODE,
            MessageNode(guest = true) to Failure.NOT_ADMITTED, MessageNode(account = "bob") to Failure.NOT_ADMITTED)) {
            expectFailure(problem) { node.open().send(messageInput) }
            assertEquals(listOf("/api/about", "/api/me"), node.calls.map { it.path })
        }
    }

    @Test fun anySuccessfulStatusIsAcceptedWithoutReadingItsOutcomeOrError() {
        for (status in 200..299) for (body in listOf("", "<unreadable>", """{"outcome":"future","error":"private"}""")) {
            assertEquals(MessageSendResult.Accepted, MessageNode(post = { NodeResponse(status, body) }).open().send(messageInput))
        }
    }

    @Test fun onlyRedirectsAndTheExact401SignInSentenceRequireSignIn() {
        for (status in 300..399) {
            assertEquals(MessageSendResult.SignInRequired, MessageNode(post = { NodeResponse(status, "private") }).open().send(messageInput))
        }
        assertEquals(MessageSendResult.SignInRequired, MessageNode(post = { NodeResponse(401, errorBody(signInReason)) }).open().send(messageInput))
        for (body in listOf(errorBody("SIGN_IN_AGAIN"), errorBody(signInReason + " extra"), "<html>private</html>", """{"error":null}""")) {
            assertEquals(MessageSendResult.Refused(401), MessageNode(post = { NodeResponse(401, body) }).open().send(messageInput))
        }
        assertEquals(MessageSendResult.Refused(403), MessageNode(post = { NodeResponse(403, errorBody(signInReason)) }).open().send(messageInput))
    }

    @Test fun everyFailureStatusIsClassifiedWithoutKeepingNodeWords() {
        for (status in 100..599) {
            if (status in 200..399) continue
            val expected = when {
                status in setOf(408, 425, 429) || status >= 500 -> MessageSendResult.Retryable()
                status >= 400 -> MessageSendResult.Refused(status)
                else -> MessageSendResult.Unexpected(status)
            }
            val result = MessageNode(post = { NodeResponse(status, errorBody("private-node-words")) }).open().send(messageInput)
            assertEquals(expected, result)
            assertFalse(result.toString().contains("private"))
        }
        for (status in listOf(-1, 0, 99, 600, Int.MAX_VALUE)) {
            assertEquals(MessageSendResult.Unexpected(), MessageNode(post = { NodeResponse(status, "private") }).open().send(messageInput))
        }
    }

    @Test fun retryAfterIsBoundedAndOnlyRetryableOutcomesKeepIt() {
        for ((seconds, expected) in listOf(null to null, -1L to null, 0L to 0L, 90L to 90L, 3601L to 3600L, Long.MAX_VALUE to 3600L)) {
            assertEquals(MessageSendResult.Retryable(expected), MessageNode(post = { NodeResponse(503, "private", seconds) }).open().send(messageInput))
        }
        assertEquals(MessageSendResult.Refused(409), MessageNode(post = { NodeResponse(409, "private", 90) }).open().send(messageInput))
    }

    @Test fun aFailedSessionNeverPostsAndKeepsItsFailureKind() {
        for (status in listOf(302, 401, 403, 409, 429, 503)) {
            val node = MessageNode(session = { NodeResponse(status, errorBody(signInReason), 45) }, post = { throw AssertionError("Unexpected POST") })
            val expected = when (status) {
                302, 401 -> MessageSendResult.SignInRequired
                429, 503 -> MessageSendResult.Retryable(45)
                else -> MessageSendResult.Refused(status)
            }
            assertEquals(expected, node.open().send(messageInput))
            assertEquals(1, node.calls.count { it.path == "/api/session" })
        }
    }

    @Test fun malformedSessionAndTransportFailureNeverBecomeTakenOrRefused() {
        for (body in listOf("{}", "not-json", """{"writeToken":""}""", """{"writeToken":"has space"}""")) {
            val node = MessageNode(session = { NodeResponse(200, body) }, post = { throw AssertionError("Invalid session posted") })
            assertEquals(MessageSendResult.Unexpected(), node.open().send(messageInput))
        }
        for ((failure, expected) in listOf(Failure.TRANSPORT to MessageSendResult.Retryable(),
            Failure.NOT_ADMITTED to MessageSendResult.SignInRequired, Failure.INVALID_RESPONSE to MessageSendResult.Unexpected())) {
            assertEquals(expected, MessageNode(post = { throw NodeFailure(failure) }).open().send(messageInput))
        }
    }

    @Test fun noOtherFailureRetriesAndASecondStaleTokenStops() {
        for ((status, reason, writes) in listOf(Triple(403, "missing or wrong write token", 2),
            Triple(403, "missing or wrong write token extra", 1), Triple(500, "missing or wrong write token", 1),
            Triple(401, signInReason, 1), Triple(503, "busy", 1))) {
            val node = MessageNode(post = { NodeResponse(status, errorBody(reason)) })
            node.open().send(messageInput)
            assertEquals(writes, node.calls.count { it.body != null })
        }
    }

    @Test fun inputIsBoundedAndRouteFieldsCannotRedirectTheSignedMessage() {
        assertEquals("SignedMessageSubmission", messageInput.toString())
        for (document in listOf("{}", "[]", "not-json", messageDocument.replace("acme", "../outside"),
            messageDocument.replace("app\"", "app/x\""), messageDocument.replace("Agent_1", "other#secret"),
            messageDocument.replace("\"alice\"", "null"), messageDocument.replace("\"body\":{", "\"body\":{\"kind\":\"answer\","),
            " ".repeat(65537), messageDocument + " ".repeat(65536))) {
            expectFailure(Failure.INVALID_INPUT) { SignedMessageSubmission(document) }
        }
        val multibyte = messageDocument.replace("A \\\"word\\\"\\n二 😀", "😀".repeat(17000))
        expectFailure(Failure.INVALID_INPUT) { SignedMessageSubmission(multibyte) }
    }
}
