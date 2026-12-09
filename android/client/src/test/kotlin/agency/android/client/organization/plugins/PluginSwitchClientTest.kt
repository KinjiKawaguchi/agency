package agency.android.client.organization.plugins

import agency.android.client.inbox.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** What a switch sends and what each answer comes to: one that may have taken effect is not known, and is neither failed nor done. */
class PluginSwitchClientTest {
    private fun entry(id: String = "p", isOn: Boolean = true) =
        """{"id":"$id","label":"Maintenance","reads":"alerts","isOn":$isOn,"settings":[],"rules":[],"attachedTo":[]}"""

    private class Fixture(guest: Boolean = false) {
        val calls = mutableListOf<String>()
        var status = 200
        var answer = ""
        var scripted: ArrayDeque<NodeResponse>? = null
        var tokens = ArrayDeque(listOf("fixture-token", "fixture-token"))
        var sessionStatus = 200
        var sessionBody: String? = null
        var sessionFailure: Failure? = null
        var sendFailure: Failure? = null
        private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList())), emptyList(), guest)
        val client = PluginSwitchClient(viewer, object : WriteChannel {
            override fun session(): NodeResponse {
                calls += "session"
                sessionFailure?.let { throw NodeFailure(it) }
                return NodeResponse(sessionStatus, sessionBody ?: """{"writeToken":"${tokens.removeFirstOrNull() ?: "fixture-token"}"}""")
            }
            override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
                calls += "$method $path ${body ?: "-"} $token"
                sendFailure?.let { throw NodeFailure(it) }
                return scripted?.removeFirstOrNull() ?: NodeResponse(status, answer)
            }
        })
    }
    private fun fixture(on: Boolean = true, guest: Boolean = false) = Fixture(guest).also { it.answer = entry(isOn = on) }

    @Test fun aGuestIsRefusedBeforeTheNetworkAndABadIdIsAFailureBeforeIt() {
        val guest = fixture(guest = true)
        assertEquals(PluginSwitch.Refused(403, ""), guest.client.switch("p", true))
        val f = fixture()
        for (id in listOf("", "P", "..", "p/../x", "p%2Fx", "p?x=1", "p/on", "a".repeat(41), " p"))
            assertEquals(id, PluginSwitch.Failed(Failure.INVALID_INPUT), f.client.switch(id, true))
        assertTrue(guest.calls.isEmpty() && f.calls.isEmpty())
    }

    @Test fun aSwitchSendsABraceAndOnlyToTheOneOnOrOffPathOfThatPlugin() {
        val f = fixture(on = true)
        assertEquals(PluginSwitch.Done(PluginEntry("p", "Maintenance", "alerts", true, emptyList(), true)), f.client.switch("p", true))
        f.answer = entry(isOn = false)
        assertEquals(PluginSwitch.Done(PluginEntry("p", "Maintenance", "alerts", false, emptyList(), true)), f.client.switch("p", false))
        assertEquals(listOf("session", "POST /api/plugins/p/on {} fixture-token", "session", "POST /api/plugins/p/off {} fixture-token"), f.calls)
    }

    @Test fun anAnswerForAnotherPluginOrTheOtherStateOrNoPluginIsNotDone() {
        val f = fixture()
        for (body in listOf(entry(id = "q"), entry(isOn = false), "{}", "null", "", "[]", entry().replace("\"isOn\":true", "\"isOn\":\"true\""), entry().replace("\"attachedTo\":[]", "\"attachedTo\":null")))
            { f.answer = body; assertEquals(body, PluginSwitch.NotKnown, f.client.switch("p", true)) }
    }

    @Test fun aSignInEndIsAFailureAndAnyOtherRefusalIsTheNodesAnswerAndAServerErrorIsNotKnown() {
        val f = fixture()
        for (status in listOf(302, 307, 401)) { f.status = status; assertEquals(PluginSwitch.Failed(Failure.NOT_ADMITTED), f.client.switch("p", true)) }
        f.calls.clear()
        f.status = 403; f.answer = """{"error":"owner only"}"""
        assertEquals(PluginSwitch.Refused(403, "owner only"), f.client.switch("p", true))
        assertEquals("an ordinary 403 is not a stale token and is not asked again", 2, f.calls.size)
        for (status in listOf(400, 404, 409)) { f.status = status; f.answer = """{"error":"gone"}"""; assertEquals(PluginSwitch.Refused(status, "gone"), f.client.switch("p", true)) }
        f.status = 429; f.answer = """{"error":"slow"}"""
        assertEquals(PluginSwitch.Refused(429, ""), f.client.switch("p", true))
        for (status in listOf(500, 502, 503, 504)) { f.status = status; assertEquals(status.toString(), PluginSwitch.NotKnown, f.client.switch("p", true)) }
    }

    @Test fun aReasonIsMadePrintableAndCut() {
        val f = fixture(); f.status = 400
        f.answer = """{"error":"bad\u202e value"}"""
        assertEquals(PluginSwitch.Refused(400, "bad? value"), f.client.switch("p", true))
        f.answer = """{"error":"${"x".repeat(500)}"}"""
        val long = (f.client.switch("p", true) as PluginSwitch.Refused).reason
        assertEquals(200, long.codePointCount(0, long.length)); assertTrue(long.endsWith("…"))
        f.answer = "not json"
        assertEquals(PluginSwitch.Refused(400, ""), f.client.switch("p", true))
    }

    @Test fun aStaleWriteTokenIsAskedForAgainOnceAndOnlyForTheNodesWordsOfIt() {
        val f = fixture()
        f.scripted = ArrayDeque(listOf(NodeResponse(403, """{"error":"$STALE_WRITE_TOKEN"}"""), NodeResponse(200, entry())))
        f.tokens = ArrayDeque(listOf("old-token", "new-token"))
        assertTrue(f.client.switch("p", true) is PluginSwitch.Done)
        assertEquals(listOf("session", "POST /api/plugins/p/on {} old-token", "session", "POST /api/plugins/p/on {} new-token"), f.calls)
        val twice = fixture()
        twice.scripted = ArrayDeque(List(3) { NodeResponse(403, """{"error":"$STALE_WRITE_TOKEN"}""") })
        assertEquals(PluginSwitch.Refused(403, STALE_WRITE_TOKEN), twice.client.switch("p", true))
        assertEquals("one retry and no more", 4, twice.calls.size)
    }

    @Test fun aFailureBeforeTheWriteIsAFailureAndOneAfterItIsNotKnown() {
        val before = fixture(); before.sessionFailure = Failure.TRANSPORT
        assertEquals(PluginSwitch.Failed(Failure.TRANSPORT), before.client.switch("p", true))
        assertEquals(listOf("session"), before.calls)
        for ((status, reason) in listOf(302 to Failure.NOT_ADMITTED, 401 to Failure.NOT_ADMITTED, 500 to Failure.REJECTED)) {
            val f = fixture(); f.sessionStatus = status
            assertEquals(PluginSwitch.Failed(reason), f.client.switch("p", true))
            assertEquals(1, f.calls.size)
        }
        val badToken = fixture(); badToken.sessionBody = """{"writeToken":"has space"}"""
        assertEquals(PluginSwitch.Failed(Failure.INVALID_RESPONSE), badToken.client.switch("p", true))
        val after = fixture(); after.sendFailure = Failure.TRANSPORT
        assertEquals(PluginSwitch.NotKnown, after.client.switch("p", true))
        assertEquals("a switch that may have gone out is not sent again", 2, after.calls.size)
    }
}
