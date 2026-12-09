package agency.android.client.pairing

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/**
 * What a signed device change sends and what each answer comes to. Every test runs against a scripted channel: nothing here reaches a node, and the change is a demo document, never one that was
 * signed by a key.
 */
class DeviceChangeClientTest {
    private val change = """{"body":{"account":"alice","at":"2026-12-10T09:00:00Z","op":"remove","device":"d-demo","org":"acme"},"signer":"d-demo2","signature":"demo"}"""

    private class Fixture(guest: Boolean = false) {
        val calls = mutableListOf<String>()
        var status = 200
        var answer = ""
        var scripted: ArrayDeque<NodeResponse>? = null
        var tokens = ArrayDeque(listOf("fixture-token", "fixture-token"))
        var sessionStatus = 200
        var sessionFailure: Failure? = null
        var sendFailure: Failure? = null
        private val viewer = Me(Account("alice", "Alice"), listOf(Org("acme", "Acme", emptyList())), emptyList(), guest)
        val client = DeviceChangeClient(viewer, object : WriteChannel {
            override fun session(): NodeResponse {
                calls += "session"
                sessionFailure?.let { throw NodeFailure(it) }
                return NodeResponse(sessionStatus, """{"writeToken":"${tokens.removeFirstOrNull() ?: "fixture-token"}"}""")
            }
            override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
                calls += "$method $path ${body ?: "-"} $token"
                sendFailure?.let { throw NodeFailure(it) }
                return scripted?.removeFirstOrNull() ?: NodeResponse(status, answer)
            }
        })
    }
    private fun fixture(answer: String = """{"outcome":"applied"}""") = Fixture().also { it.answer = answer }

    @Test fun aGuestIsRefusedBeforeTheNetworkAndABodyThatIsNoBoundedObjectIsAFailureBeforeIt() {
        val guest = Fixture(guest = true)
        assertEquals(DeviceChangeResult.Refused(403, ""), guest.client.send(change))
        val f = fixture()
        for (body in listOf("", "[]", "null", "\"x\"", "7", "not json", "{", "{\"a\":\"" + "x".repeat(MOST_CHANGE_BYTES) + "\"}"))
            assertEquals(body.take(20), DeviceChangeResult.Failed(Failure.INVALID_INPUT), f.client.send(body))
        assertTrue(guest.calls.isEmpty() && f.calls.isEmpty())
    }

    @Test fun theBodyIsSentAsItIsToTheOnePathAndNeverTwice() {
        val f = fixture()
        assertEquals(DeviceChangeResult.Taken(DeviceChangeOutcome.APPLIED, null), f.client.send(change))
        assertEquals(listOf("session", "POST /api/devices/changes $change fixture-token"), f.calls)
    }

    @Test fun aBodyOfTheMostBytesIsSentAndOneOfMoreBytesThanCharactersIsNot() {
        val filler = "x".repeat(MOST_CHANGE_BYTES - """{"a":""}""".length)
        val atMost = """{"a":"$filler"}"""
        assertEquals(MOST_CHANGE_BYTES, atMost.toByteArray().size)
        assertTrue(fixture().client.send(atMost) is DeviceChangeResult.Taken)
        val wide = """{"a":"${"あ".repeat(MOST_CHANGE_BYTES / 3)}"}"""
        assertTrue(wide.length <= MOST_CHANGE_BYTES && wide.toByteArray().size > MOST_CHANGE_BYTES)
        assertEquals(DeviceChangeResult.Failed(Failure.INVALID_INPUT), fixture().client.send(wide))
    }

    @Test fun eachOfTheFourOutcomesIsReadAndAnythingElseIsNotKnown() {
        for ((word, outcome) in listOf("applied" to DeviceChangeOutcome.APPLIED, "delivered" to DeviceChangeOutcome.DELIVERED, "pending" to DeviceChangeOutcome.PENDING, "queued" to DeviceChangeOutcome.QUEUED))
            assertEquals(word, DeviceChangeResult.Taken(outcome, null), fixture("""{"outcome":"$word"}""").client.send(change))
        for (body in listOf("""{"outcome":"done"}""", """{"outcome":"APPLIED"}""", """{"outcome":""}""", """{"outcome":null}""", """{"outcome":1}""", "{}", "[]", "null", "", "not json"))
            assertEquals(body, DeviceChangeResult.NotKnown, fixture(body).client.send(change))
    }

    @Test fun theNodesMessageIsKeptOnlyWhereItGivesOneAndIsMadePrintableAndCut() {
        assertEquals(DeviceChangeResult.Taken(DeviceChangeOutcome.PENDING, "waiting for the owner"), fixture("""{"outcome":"pending","message":"waiting for the owner"}""").client.send(change))
        assertEquals(DeviceChangeResult.Taken(DeviceChangeOutcome.QUEUED, null), fixture("""{"outcome":"queued","message":null}""").client.send(change))
        assertEquals(DeviceChangeResult.Taken(DeviceChangeOutcome.PENDING, "a? b"), fixture("""{"outcome":"pending","message":"a‮ b"}""").client.send(change))
        val long = (fixture("""{"outcome":"pending","message":"${"x".repeat(500)}"}""").client.send(change) as DeviceChangeResult.Taken).message!!
        assertEquals(200, long.codePointCount(0, long.length))
        for (message in listOf("\"\"", "\"   \"", "7", "[]")) assertEquals(message, DeviceChangeResult.NotKnown, fixture("""{"outcome":"pending","message":$message}""").client.send(change))
    }

    @Test fun aSignInEndIsAFailureTheNodesRefusalIsItsAnswerAndAServerErrorIsNotKnown() {
        val f = fixture()
        for (status in listOf(302, 307, 401)) { f.status = status; assertEquals(DeviceChangeResult.Failed(Failure.NOT_ADMITTED), f.client.send(change)) }
        f.calls.clear()
        f.status = 403; f.answer = """{"error":"not a device of yours"}"""
        assertEquals(DeviceChangeResult.Refused(403, "not a device of yours"), f.client.send(change))
        assertEquals("an ordinary 403 is not a stale token and is not asked again", 2, f.calls.size)
        for (status in listOf(400, 404, 409)) { f.status = status; f.answer = """{"error":"refused"}"""; assertEquals(DeviceChangeResult.Refused(status, "refused"), f.client.send(change)) }
        f.status = 429; f.answer = """{"error":"slow"}"""
        assertEquals(DeviceChangeResult.Refused(429, ""), f.client.send(change))
        for (status in listOf(500, 502, 503, 504)) { f.status = status; assertEquals(status.toString(), DeviceChangeResult.NotKnown, f.client.send(change)) }
    }

    @Test fun aStaleWriteTokenIsAskedForAgainOnceAndOnlyForTheNodesWordsOfIt() {
        val f = fixture()
        f.scripted = ArrayDeque(listOf(NodeResponse(403, """{"error":"$STALE_WRITE_TOKEN"}"""), NodeResponse(200, """{"outcome":"delivered"}""")))
        f.tokens = ArrayDeque(listOf("old-token", "new-token"))
        assertEquals(DeviceChangeResult.Taken(DeviceChangeOutcome.DELIVERED, null), f.client.send(change))
        assertEquals(listOf("session", "POST /api/devices/changes $change old-token", "session", "POST /api/devices/changes $change new-token"), f.calls)
        val twice = fixture()
        twice.scripted = ArrayDeque(List(3) { NodeResponse(403, """{"error":"$STALE_WRITE_TOKEN"}""") })
        assertEquals(DeviceChangeResult.Refused(403, STALE_WRITE_TOKEN), twice.client.send(change))
        assertEquals("one retry and no more", 4, twice.calls.size)
    }

    @Test fun aFailureBeforeTheWriteIsAFailureAndOneAfterItIsNotKnownAndNotSentAgain() {
        val before = fixture(); before.sessionFailure = Failure.TRANSPORT
        assertEquals(DeviceChangeResult.Failed(Failure.TRANSPORT), before.client.send(change))
        assertEquals(listOf("session"), before.calls)
        for ((status, reason) in listOf(302 to Failure.NOT_ADMITTED, 401 to Failure.NOT_ADMITTED, 500 to Failure.REJECTED)) {
            val f = fixture(); f.sessionStatus = status
            assertEquals(DeviceChangeResult.Failed(reason), f.client.send(change))
            assertEquals(1, f.calls.size)
        }
        val after = fixture(); after.sendFailure = Failure.TRANSPORT
        assertEquals(DeviceChangeResult.NotKnown, after.client.send(change))
        assertEquals("a change that may have gone out is not sent again", 2, after.calls.size)
    }
}
