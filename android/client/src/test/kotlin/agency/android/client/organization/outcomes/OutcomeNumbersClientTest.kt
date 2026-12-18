package agency.android.client.organization.outcomes

import agency.android.client.inbox.*
import agency.android.client.node.*
import java.math.BigDecimal
import java.time.LocalDate
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/**
 * What the owner's entry sends and what each answer comes to. The body is the KPI, the day and the number and no other member; an entry is not repeatable, so a write whose answer did not
 * come is not known and is not sent again; the history is asked of the owner's node for one KPI and each of its entries must be of that KPI.
 */
class OutcomeNumbersClientTest {
    private val input = NumberInput("revenue", LocalDate.of(2026, 12, 4), BigDecimal("12.50"))
    private val answered = entry()

    @Test fun theBodyIsTheKpiTheDayAndTheNumberAndNoOtherMember() {
        val f = Fixture(); f.answer = answered
        assertEquals(NumberWrite.Done(NumberEntry("revenue", "2026-12-04", 12.5, "2026-12-04T09:00:00Z")), f.client.enter("acme", input))
        assertEquals(listOf("session", "POST /api/orgs/acme/outcomes/observations fixture-token"), f.calls)
        val sent = Json.parseToJsonElement(f.bodies.single()).jsonObject
        assertEquals(setOf("kpi", "date", "value"), sent.keys)
        assertEquals(JsonPrimitive("revenue"), sent.getValue("kpi"))
        assertEquals(JsonPrimitive("2026-12-04"), sent.getValue("date"))
    }

    @Test fun theNumberIsTheDecimalThatWasWrittenAndNeverAnExponent() {
        assertEquals("""{"kpi":"revenue","date":"2026-12-04","value":12.5}""", observationBody(input))
        assertTrue(observationBody(input.copy(value = BigDecimal("1e-7"))).endsWith(""""value":0.0000001}"""))
        assertTrue(observationBody(input.copy(value = BigDecimal("1E+7"))).endsWith(""""value":10000000}"""))
        assertTrue(observationBody(input.copy(value = BigDecimal("-0.50"))).endsWith(""""value":-0.5}"""))
        assertTrue(observationBody(input.copy(value = BigDecimal("0.000"))).endsWith(""""value":0}"""))
        assertTrue(observationBody(input.copy(value = BigDecimal("1000000000000000"))).endsWith(""""value":1000000000000000}"""))
    }

    @Test fun aGuestAndAnOrgOfNoAccountAreRefusedBeforeTheNetworkAndABadIdIsAFailureBeforeIt() {
        val guest = Fixture(guest = true)
        assertEquals(NumberWrite.Refused(403, ""), guest.client.enter("acme", input))
        assertEquals(NumberHistoryRead.Denied, guest.client.history("acme", "revenue"))
        val f = Fixture()
        assertEquals(NumberWrite.Refused(403, ""), f.client.enter("outside", input))
        assertEquals(NumberHistoryRead.Denied, f.client.history("outside", "revenue"))
        assertEquals(NumberWrite.Failed(Failure.INVALID_INPUT), f.client.enter("../acme", input))
        assertEquals(NumberWrite.Failed(Failure.INVALID_INPUT), f.client.enter("acme", input.copy(kpi = "a/../b")))
        assertEquals(NumberHistoryRead.Failed(Failure.INVALID_INPUT), f.client.history("acme", "a&limit=1"))
        assertEquals(NumberHistoryRead.Failed(Failure.INVALID_INPUT), f.client.history("a/b", "revenue"))
        assertTrue(guest.calls.isEmpty() && f.calls.isEmpty() && f.paths.isEmpty())
    }

    @Test fun aNumberBeyondAQuadrillionIsAFailureBeforeAnythingIsSent() {
        val f = Fixture()
        assertEquals(NumberWrite.Failed(Failure.INVALID_INPUT), f.client.enter("acme", input.copy(value = BigDecimal("1000000000000000.01"))))
        assertEquals(NumberWrite.Failed(Failure.INVALID_INPUT), f.client.enter("acme", input.copy(value = BigDecimal("-1e16"))))
        assertTrue(f.calls.isEmpty())
    }

    @Test fun anAnswerForAnotherKpiAnotherDayAnotherNumberOrNoEntryIsNotDone() {
        val f = Fixture()
        for (body in listOf(entry(kpi = "cost"), entry(date = "2026-12-03"), entry(value = "12.6"), "{}", "null", "", "[]", entry(date = "2026-02-30"), entry(value = "\"12.5\""), entry(at = ""))) {
            f.answer = body
            assertEquals(body, NumberWrite.NotKnown, f.client.enter("acme", input))
        }
    }

    @Test fun aSignInEndIsAFailureAndAnyOtherRefusalIsTheNodesAnswer() {
        val f = Fixture()
        for (status in listOf(302, 307, 401)) { f.status = status; assertEquals(NumberWrite.Failed(Failure.NOT_ADMITTED), f.client.enter("acme", input)) }
        f.calls.clear()
        f.status = 403; f.answer = """{"error":"owner only"}"""
        assertEquals(NumberWrite.Refused(403, "owner only"), f.client.enter("acme", input))
        assertEquals("an ordinary 403 is not a stale token and is not asked again", 2, f.calls.size)
        for (status in listOf(400, 404, 409)) { f.status = status; f.answer = """{"error":"full"}"""; assertEquals(NumberWrite.Refused(status, "full"), f.client.enter("acme", input)) }
        f.status = 429; f.answer = """{"error":"slow"}"""
        assertEquals(NumberWrite.Refused(429, ""), f.client.enter("acme", input))
        for (status in listOf(500, 502, 503, 504)) { f.status = status; assertEquals(status.toString(), NumberWrite.NotKnown, f.client.enter("acme", input)) }
    }

    @Test fun aStaleWriteTokenIsAskedForAgainOnceAndOnlyForTheNodesWordsOfIt() {
        val f = Fixture()
        f.scripted = ArrayDeque(listOf(NodeResponse(403, """{"error":"$STALE_WRITE_TOKEN"}"""), NodeResponse(200, answered)))
        f.tokens = ArrayDeque(listOf("old-token", "new-token"))
        assertTrue(f.client.enter("acme", input) is NumberWrite.Done)
        assertEquals(listOf("session", "POST /api/orgs/acme/outcomes/observations old-token", "session", "POST /api/orgs/acme/outcomes/observations new-token"), f.calls)
    }

    @Test fun aFailureBeforeTheWriteIsAFailureAndOneAfterItIsNotKnownAndNotSentAgain() {
        val before = Fixture(); before.sessionFailure = Failure.TRANSPORT
        assertEquals(NumberWrite.Failed(Failure.TRANSPORT), before.client.enter("acme", input))
        assertEquals(listOf("session"), before.calls)
        val after = Fixture(); after.sendFailure = Failure.TRANSPORT
        assertEquals(NumberWrite.NotKnown, after.client.enter("acme", input))
        assertEquals("a write that may have gone out is not sent again", 2, after.calls.size)
    }

    @Test fun theHistoryIsAskedForOneKpiAndGivenAsTheNodeListsIt() {
        val f = Fixture(); f.body = "[${entry(date = "2026-12-04", at = "2026-12-04T10:00:00Z")},${entry(date = "2026-12-04", at = "2026-12-04T09:00:00Z")}]"
        val read = f.client.history("acme", "revenue") as NumberHistoryRead.Ready
        assertEquals(listOf("2026-12-04T10:00:00Z", "2026-12-04T09:00:00Z"), read.entries.map { it.enteredAt })
        assertEquals(listOf("/api/orgs/acme/outcomes/observations?kpi=revenue&limit=100"), f.paths)
        f.body = "[]"
        assertEquals(NumberHistoryRead.Ready(emptyList()), f.client.history("acme", "revenue"))
    }

    @Test fun aHistoryWithAnEntryOfAnotherKpiOrTooManyOrOfAnotherShapeIsNotTaken() {
        val f = Fixture()
        val bad = listOf("[${entry(kpi = "cost")}]", "[${List(101) { entry() }.joinToString(",")}]", "{}", "null", "", "[1]", "[{}]", "[${entry(value = "\"1\"")}]", "[${entry(date = "x")}]")
        for (body in bad) { f.body = body; assertEquals(body.take(40), NumberHistoryRead.Failed(Failure.INVALID_RESPONSE), f.client.history("acme", "revenue")) }
        f.body = "[${List(100) { entry() }.joinToString(",")}]"
        assertEquals(100, (f.client.history("acme", "revenue") as NumberHistoryRead.Ready).entries.size)
    }

    @Test fun aBodyThatIsNotAListOfEntriesIsAFailureAndNeverAnEmptyHistory() {
        val f = Fixture()
        val bodies = listOf("", " ", "[", "]", "[]]", "[] []", "\"[]\"", "{\"entries\":[]}", "{}", "null", "true", "0", "[null]", "[[]]", "[{}", "<html>[]</html>", "\u0000", "[]x", "x[]")
        for (body in bodies) { f.body = body; assertEquals(body, NumberHistoryRead.Failed(Failure.INVALID_RESPONSE), f.client.history("acme", "revenue")) }
        f.body = "[]"
        assertEquals("only a list is a history, and an empty list is an empty history", NumberHistoryRead.Ready(emptyList()), f.client.history("acme", "revenue"))
        f.body = " [ ] "
        assertEquals(NumberHistoryRead.Ready(emptyList()), f.client.history("acme", "revenue"))
    }

    @Test fun aNodeThatRefusesTheHistoryHasNoneToShowAndAnotherFailureIsSaid() {
        val f = Fixture()
        for (status in listOf(403, 404)) { f.historyStatus = status; assertEquals(NumberHistoryRead.Denied, f.client.history("acme", "revenue")) }
        for (status in listOf(302, 401)) { f.historyStatus = status; assertEquals(NumberHistoryRead.Failed(Failure.NOT_ADMITTED), f.client.history("acme", "revenue")) }
        for (status in listOf(400, 500)) { f.historyStatus = status; assertEquals(NumberHistoryRead.Failed(Failure.REJECTED), f.client.history("acme", "revenue")) }
        f.offline = true
        assertEquals(NumberHistoryRead.Failed(Failure.TRANSPORT), f.client.history("acme", "revenue"))
    }

    private fun entry(kpi: String = "revenue", date: String = "2026-12-04", value: String = "12.5", at: String = "2026-12-04T09:00:00Z") =
        """{"kpi":"$kpi","date":"$date","value":$value,"source":{"kind":"manual"},"enteredAt":"$at","enteredBy":"owner"}"""

    private class Fixture(guest: Boolean = false) {
        val calls = mutableListOf<String>()
        val bodies = mutableListOf<String>()
        val paths = mutableListOf<String>()
        var status = 200
        var answer = ""
        var body = "[]"
        var historyStatus = 200
        var offline = false
        var scripted: ArrayDeque<NodeResponse>? = null
        var tokens = ArrayDeque(listOf("fixture-token", "fixture-token"))
        var sessionFailure: Failure? = null
        var sendFailure: Failure? = null
        private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("other", "Other", emptyList())), emptyList(), guest)
        val client = OutcomeNumbersClient(viewer, object : WriteChannel {
            override fun session(): NodeResponse {
                calls += "session"
                sessionFailure?.let { throw NodeFailure(it) }
                return NodeResponse(200, """{"writeToken":"${tokens.removeFirstOrNull() ?: "fixture-token"}"}""")
            }
            override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
                calls += "$method $path $token"
                body?.let { bodies += it }
                sendFailure?.let { throw NodeFailure(it) }
                return scripted?.removeFirstOrNull() ?: NodeResponse(status, answer)
            }
        }) {
            paths += it
            if (offline) throw NodeFailure(Failure.TRANSPORT)
            NodeResponse(historyStatus, body)
        }
    }
}
