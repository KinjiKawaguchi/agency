package agency.android.client.organization.plugins

import agency.android.client.inbox.*
import agency.android.client.node.*
import agency.android.client.organization.OrganizationClient
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** What an add, a save and a detach send, and what each answer comes to: a write whose answer did not come is not known, and is neither failed nor done. */
class PluginWriteClientTest {
    private val limits = listOf(PluginLimit("alerts", "0"))
    private val held = buildJsonObject { put("window", 7); put("host", "git.example"); put("lines", JsonArray(listOf(JsonPrimitive("a"), JsonPrimitive("b")))) }

    @Test fun aGuestAndAnOrgOfNoAccountAreRefusedBeforeTheNetworkAndABadIdIsAFailureBeforeIt() {
        val guest = WriteFixture(guest = true)
        assertEquals(PluginWrite.Refused(403, ""), guest.client.attach("acme", "app", "p", AttachInput()))
        val f = WriteFixture()
        assertEquals(PluginWrite.Refused(403, ""), f.client.detach("outside", "app", "p"))
        assertEquals(PluginWrite.Failed(Failure.INVALID_INPUT), f.client.attach("../acme", "app", "p", AttachInput()))
        assertEquals(PluginWrite.Failed(Failure.INVALID_INPUT), f.client.detach("acme", "app", "p/../x"))
        assertTrue(guest.calls.isEmpty() && f.calls.isEmpty())
    }

    @Test fun aNoticeAndARequestAreOfferedOnlyWhereTheNodeListsRuleActions() {
        val channel = object : WriteChannel {
            override fun session() = NodeResponse(200, "{}")
            override fun send(method: HttpMethod, path: String, token: String, body: String?) = NodeResponse(204, "")
        }
        fun offers(capabilities: Set<String>) = OrganizationClient(capabilities, Me(Account("owner", "Owner"), emptyList(), emptyList(), false), channel) { NodeResponse(200, "{}") }
            .unitPage.pluginWrites!!.offersRuleActions
        assertTrue(offers(setOf("plugins", "ruleActions")))
        assertFalse(offers(setOf("plugins")))
    }

    @Test fun anAddSendsNothingButBraces() {
        val f = WriteFixture()
        assertEquals(PluginWrite.Done(Attached("p", 3600)), f.client.attach("acme", "app", "p", AttachInput()))
        assertEquals(listOf("session", "PUT /api/orgs/acme/units/app/plugins/p {} fixture-token"), f.calls)
    }

    @Test fun aSaveSendsTheFourMembersAndNoOther() {
        val f = WriteFixture(); f.answer = attachedBody(every = 86_400)
        f.client.attach("acme", "app", "p", AttachInput(86_400, listOf("mark", "notify"), limits, held))
        val sent = Json.parseToJsonElement(f.bodies.single()).jsonObject
        assertEquals(setOf("settings", "limits", "onBroken", "everySeconds"), sent.keys)
        assertEquals(held, sent.getValue("settings"))
        assertEquals("""[{"rule":"alerts","limit":"0"}]""", sent.getValue("limits").toString())
        assertEquals("""["mark","notify"]""", sent.getValue("onBroken").toString())
        assertEquals(JsonPrimitive(86_400), sent.getValue("everySeconds"))
    }

    @Test fun whatTheNodeCannotTakeIsRefusedBeforeAnythingIsSent() {
        val f = WriteFixture()
        val bad = listOf(AttachInput(299), AttachInput(86_401), AttachInput(onBroken = listOf("Mark")), AttachInput(onBroken = listOf("a", "b", "c", "d")), AttachInput(limits = listOf(PluginLimit("", "1"))),
            AttachInput(settings = buildJsonObject { put("x", "y".repeat(5000)) }))
        for (input in bad) assertEquals(input.toString().take(60), PluginWrite.Failed(Failure.INVALID_INPUT), f.client.attach("acme", "app", "p", input))
        assertTrue(f.calls.isEmpty())
    }

    @Test fun anAnswerForAnotherAttachmentOrAnotherIntervalIsNotDone() {
        val f = WriteFixture()
        for (body in listOf(attachedBody(org = "other"), attachedBody(unit = "site"), attachedBody(plugin = "q"), "{}", "null", "", attachedBody(every = 7200))) {
            f.answer = body
            assertEquals(body, PluginWrite.NotKnown, f.client.attach("acme", "app", "p", AttachInput(3600)))
        }
    }

    @Test fun aDeleteIsDoneOnA204AndOnlyOnThat() {
        val f = WriteFixture(); f.status = 204; f.answer = ""
        assertEquals(PluginWrite.Done(null), f.client.detach("acme", "app", "p"))
        assertEquals("DELETE /api/orgs/acme/units/app/plugins/p - fixture-token", f.calls.last())
        for (status in listOf(200, 201, 202)) { f.status = status; assertEquals(status.toString(), PluginWrite.NotKnown, f.client.detach("acme", "app", "p")) }
    }

    @Test fun aSignInEndIsAFailureAndAnyOtherRefusalIsTheNodesAnswer() {
        val f = WriteFixture()
        for (status in listOf(302, 307, 401)) { f.status = status; assertEquals(PluginWrite.Failed(Failure.NOT_ADMITTED), f.client.detach("acme", "app", "p")) }
        f.calls.clear()
        f.status = 403; f.answer = """{"error":"owner only"}"""
        assertEquals(PluginWrite.Refused(403, "owner only"), f.client.detach("acme", "app", "p"))
        assertEquals("an ordinary 403 is not a stale token and is not asked again", 2, f.calls.size)
        f.calls.clear()
        for (status in listOf(400, 404, 409)) { f.status = status; f.answer = """{"error":"a limit passed"}"""; assertEquals(PluginWrite.Refused(status, "a limit passed"), f.client.attach("acme", "app", "p", AttachInput())) }
        f.status = 429; f.answer = """{"error":"slow"}"""
        assertEquals(PluginWrite.Refused(429, ""), f.client.detach("acme", "app", "p"))
        for (status in listOf(500, 502, 503, 504)) { f.status = status; assertEquals(status.toString(), PluginWrite.NotKnown, f.client.detach("acme", "app", "p")) }
    }

    @Test fun aReasonIsMadePrintableAndCut() {
        val f = WriteFixture(); f.status = 400
        f.answer = """{"error":"bad‮ value"}"""
        assertEquals(PluginWrite.Refused(400, "bad? value"), f.client.attach("acme", "app", "p", AttachInput()))
        f.answer = """{"error":"${"x".repeat(500)}"}"""
        val long = (f.client.attach("acme", "app", "p", AttachInput()) as PluginWrite.Refused).reason
        assertEquals(200, long.codePointCount(0, long.length)); assertTrue(long.endsWith("…"))
        f.answer = "not json"
        assertEquals(PluginWrite.Refused(400, ""), f.client.attach("acme", "app", "p", AttachInput()))
    }

    @Test fun aStaleWriteTokenIsAskedForAgainOnceAndOnlyForTheNodesWordsOfIt() {
        val f = WriteFixture()
        f.scripted = ArrayDeque(listOf(NodeResponse(403, """{"error":"$STALE_WRITE_TOKEN"}"""), NodeResponse(200, attachedBody())))
        f.tokens = ArrayDeque(listOf("old-token", "new-token"))
        assertEquals(PluginWrite.Done(Attached("p", 3600)), f.client.attach("acme", "app", "p", AttachInput()))
        assertEquals(listOf("session", "PUT /api/orgs/acme/units/app/plugins/p {} old-token", "session", "PUT /api/orgs/acme/units/app/plugins/p {} new-token"), f.calls)
        val twice = WriteFixture()
        twice.scripted = ArrayDeque(List(3) { NodeResponse(403, """{"error":"$STALE_WRITE_TOKEN"}""") })
        assertEquals(PluginWrite.Refused(403, STALE_WRITE_TOKEN), twice.client.detach("acme", "app", "p"))
        assertEquals("one retry and no more", 4, twice.calls.size)
    }

    @Test fun theStaleTokenIsTheNodesOwnWordsAndTheDecisionsAndThePluginWritesAskForItAsOne() {
        assertEquals("missing or wrong write token", STALE_WRITE_TOKEN)
    }

    @Test fun aFailureBeforeTheWriteIsAFailureAndOneAfterItIsNotKnown() {
        val before = WriteFixture(); before.sessionFailure = Failure.TRANSPORT
        assertEquals(PluginWrite.Failed(Failure.TRANSPORT), before.client.detach("acme", "app", "p"))
        assertEquals(listOf("session"), before.calls)
        for ((status, reason) in listOf(302 to Failure.NOT_ADMITTED, 401 to Failure.NOT_ADMITTED, 500 to Failure.REJECTED)) {
            val f = WriteFixture(); f.sessionStatus = status
            assertEquals(PluginWrite.Failed(reason), f.client.detach("acme", "app", "p"))
            assertEquals(1, f.calls.size)
        }
        val badToken = WriteFixture(); badToken.sessionBody = """{"writeToken":"has space"}"""
        assertEquals(PluginWrite.Failed(Failure.INVALID_RESPONSE), badToken.client.detach("acme", "app", "p"))
        val after = WriteFixture(); after.sendFailure = Failure.TRANSPORT
        assertEquals(PluginWrite.NotKnown, after.client.attach("acme", "app", "p", AttachInput()))
        assertEquals(PluginWrite.NotKnown, after.client.detach("acme", "app", "p"))
        assertEquals("a write that may have gone out is not sent again", 4, after.calls.size)
    }
}

private fun attachedBody(org: String = "acme", unit: String = "app", plugin: String = "p", every: Long = 3600) =
    """{"org":"$org","unit":"$unit","plugin":"$plugin","settings":{},"limits":[],"onBroken":[],"everySeconds":$every}"""

private class WriteFixture(guest: Boolean = false) {
    val calls = mutableListOf<String>()
    val bodies = mutableListOf<String>()
    var status = 200
    var answer = attachedBody()
    var scripted: ArrayDeque<NodeResponse>? = null
    var tokens = ArrayDeque(listOf("fixture-token", "fixture-token"))
    var sessionStatus = 200
    var sessionBody: String? = null
    var sessionFailure: Failure? = null
    var sendFailure: Failure? = null
    private val viewer = Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("other", "Other", emptyList())), emptyList(), guest)
    val client = PluginWriteClient(viewer, object : WriteChannel {
        override fun session(): NodeResponse {
            calls += "session"
            sessionFailure?.let { throw NodeFailure(it) }
            return NodeResponse(sessionStatus, sessionBody ?: """{"writeToken":"${tokens.removeFirstOrNull() ?: "fixture-token"}"}""")
        }
        override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse {
            calls += "$method $path ${body ?: "-"} $token"
            body?.let { bodies += it }
            sendFailure?.let { throw NodeFailure(it) }
            return scripted?.removeFirstOrNull() ?: NodeResponse(status, answer)
        }
    })
}
