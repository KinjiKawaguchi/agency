package agency.android.client.held

import agency.android.client.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** What the terms and the signed approval of a held change send, and what each answer comes to. Every test runs against a scripted channel: nothing here reaches a node. */
class HeldApprovalClientTest {
    private val handle = "q3K9vW2mXa7bC4dE6fG8hJ0kL1nP5rS7tU9wY2zA4bC"
    private val approval = """{"body":{"org":"acme"},"signer":"d-demo","signature":"demo"}"""

    private class Fixture {
        val calls = mutableListOf<String>()
        var readStatus = 200
        var readBody = """{"org":"acme"}"""
        var status = 200
        var answer = """{"org":"acme","version":3}"""
        var sendFailure: Failure? = null
        var sessionStatus = 200
        val client = HeldApprovalClient({ path -> calls += "GET $path"; NodeResponse(readStatus, readBody) }, object : WriteChannel {
            override fun session(): NodeResponse { calls += "session"; return NodeResponse(sessionStatus, """{"writeToken":"fixture-token"}""") }
            override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
                calls += "$method $path ${body ?: "-"} $token"
                sendFailure?.let { throw NodeFailure(it) }
                return NodeResponse(status, answer)
            }
        })
    }

    @Test fun theTermsAreReadFromTheOnePathAndPassedOnAsTheyAre() {
        val f = Fixture()
        assertEquals(HeldTermsResult.Read("""{"org":"acme"}"""), f.client.terms("acme", handle))
        assertEquals(listOf("GET /api/orgs/acme/root-changes/$handle/approval"), f.calls)
    }

    @Test fun anOrgOrHandleThatIsNoPathPartIsFailedBeforeTheNetwork() {
        val f = Fixture()
        for (org in listOf("", "Acme", "a/b", "a b", "..", "acme?x=1"))
            assertEquals(org, HeldTermsResult.Failed(Failure.INVALID_INPUT), f.client.terms(org, handle))
        for (bad in listOf("", "a/b", "a b", "..", "x?y", "é", "a".repeat(65)))
            assertEquals(bad, HeldTermsResult.Failed(Failure.INVALID_INPUT), f.client.terms("acme", bad))
        for (bad in listOf("", "a/b", "x?y", "a".repeat(65)))
            assertEquals(bad, HeldApprovalResult.Failed(Failure.INVALID_INPUT), f.client.approve("acme", bad, approval))
        assertTrue(f.calls.isEmpty())
        assertEquals(HeldTermsResult.Read("""{"org":"acme"}"""), f.client.terms("acme", "a".repeat(64)))
    }

    @Test fun termsThatAreNotABoundedObjectAreNotRead() {
        for (body in listOf("", "[]", "null", "\"x\"", "7", "not json", "{", "{\"a\":\"" + "x".repeat(MOST_TERMS_BYTES) + "\"}")) {
            val f = Fixture().also { it.readBody = body }
            assertEquals(body.take(20), HeldTermsResult.Failed(Failure.INVALID_RESPONSE), f.client.terms("acme", handle))
        }
    }

    @Test fun eachRefusalOfTheTermsIsTheNodesReasonAndASignInThatEndedIsNot() {
        for (status in listOf(403, 404, 409)) {
            val f = Fixture().also { it.readStatus = status; it.readBody = """{"error":"approvals are off"}""" }
            assertEquals(status.toString(), HeldTermsResult.Refused(status, "approvals are off"), f.client.terms("acme", handle))
        }
        for (status in listOf(301, 302, 401)) {
            val f = Fixture().also { it.readStatus = status }
            assertEquals(status.toString(), HeldTermsResult.Failed(Failure.NOT_ADMITTED), f.client.terms("acme", handle))
        }
        for (status in listOf(500, 503)) {
            val f = Fixture().also { it.readStatus = status }
            assertEquals(status.toString(), HeldTermsResult.Failed(Failure.REJECTED), f.client.terms("acme", handle))
        }
    }

    @Test fun theApprovalIsSentOnceAsItIsToTheOnePath() {
        val f = Fixture()
        assertEquals(HeldApprovalResult.Signed(3), f.client.approve("acme", handle, approval))
        assertEquals(listOf("session", "POST /api/orgs/acme/root-changes/$handle/approve $approval fixture-token"), f.calls)
    }

    @Test fun anApprovalThatIsNoBoundedObjectIsAFailureBeforeTheNetwork() {
        val f = Fixture()
        for (body in listOf("", "[]", "null", "\"x\"", "7", "not json", "{", "{\"a\":\"" + "x".repeat(MOST_APPROVAL_BYTES) + "\"}"))
            assertEquals(body.take(20), HeldApprovalResult.Failed(Failure.INVALID_INPUT), f.client.approve("acme", handle, body))
        assertTrue(f.calls.isEmpty())
    }

    @Test fun anApprovalOfTheMostBytesIsSentAndOneOfMoreBytesThanCharactersIsNot() {
        val filler = "x".repeat(MOST_APPROVAL_BYTES - """{"a":""}""".length)
        val atMost = """{"a":"$filler"}"""
        assertEquals(MOST_APPROVAL_BYTES, atMost.toByteArray().size)
        assertTrue(Fixture().client.approve("acme", handle, atMost) is HeldApprovalResult.Signed)
        val wide = """{"a":"${"あ".repeat(MOST_APPROVAL_BYTES / 3)}"}"""
        assertTrue(wide.length <= MOST_APPROVAL_BYTES && wide.toByteArray().size > MOST_APPROVAL_BYTES)
        assertEquals(HeldApprovalResult.Failed(Failure.INVALID_INPUT), Fixture().client.approve("acme", handle, wide))
    }

    @Test fun theVersionIsAWholeNumberAboveZeroAndAnythingElseIsNotKnown() {
        for (body in listOf("""{"version":0}""", """{"version":-1}""", """{"version":"3"}""", """{"version":3.5}""", """{"version":null}""", "{}", "[]", "null", "", "not json"))
            assertEquals(body, HeldApprovalResult.NotKnown, Fixture().also { it.answer = body }.client.approve("acme", handle, approval))
        assertEquals(HeldApprovalResult.Signed(1), Fixture().also { it.answer = """{"version":1}""" }.client.approve("acme", handle, approval))
    }

    @Test fun eachRefusalOfAnApprovalIsTheNodesStatusAndReason() {
        for (status in listOf(400, 401, 403, 404, 409)) {
            val f = Fixture().also { it.status = status; it.answer = """{"error":"the approval does not hold"}""" }
            assertEquals(status.toString(), HeldApprovalResult.Refused(status, "the approval does not hold"), f.client.approve("acme", handle, approval))
        }
        val limited = Fixture().also { it.status = 429; it.answer = """{"error":"too many"}""" }
        assertEquals(HeldApprovalResult.Refused(429, ""), limited.client.approve("acme", handle, approval))
        val control = Fixture().also { it.status = 409; it.answer = "{\"error\":\"a\\u202Eb\"}" }
        val shown = (control.client.approve("acme", handle, approval) as HeldApprovalResult.Refused).reason
        assertFalse(shown, shown.contains('\u202E'))
    }

    @Test fun aSignInThatEndedIsFailedAndAnAnswerThatNeverCameIsNotKnown() {
        for (status in listOf(301, 302)) assertEquals(HeldApprovalResult.Failed(Failure.NOT_ADMITTED), Fixture().also { it.status = status }.client.approve("acme", handle, approval))
        for (status in listOf(500, 502)) assertEquals(HeldApprovalResult.NotKnown, Fixture().also { it.status = status }.client.approve("acme", handle, approval))
        assertEquals(HeldApprovalResult.NotKnown, Fixture().also { it.sendFailure = Failure.TRANSPORT }.client.approve("acme", handle, approval))
        assertEquals(HeldApprovalResult.Failed(Failure.NOT_ADMITTED), Fixture().also { it.sessionStatus = 401 }.client.approve("acme", handle, approval))
    }

    @Test fun aStaleWriteTokenIsSentAgainOnceAndAnotherRefusalIsNot() {
        val f = Fixture().also { it.status = 403; it.answer = """{"error":"$STALE_WRITE_TOKEN"}""" }
        assertEquals(HeldApprovalResult.Refused(403, STALE_WRITE_TOKEN), f.client.approve("acme", handle, approval))
        assertEquals(2, f.calls.count { it.startsWith("POST") })
        val other = Fixture().also { it.status = 403; it.answer = """{"error":"not the owner"}""" }
        assertEquals(HeldApprovalResult.Refused(403, "not the owner"), other.client.approve("acme", handle, approval))
        assertEquals(1, other.calls.count { it.startsWith("POST") })
    }
}
