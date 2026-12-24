package agency.android.client.node

import agency.android.client.fixture
import agency.android.client.organization.kpis.NewKpi
import agency.android.client.organization.kpis.NewKpiUnit
import agency.android.client.organization.outcomes.NumberInput
import agency.android.client.organization.plugins.AttachInput
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.PairingIdentity
import agency.android.client.release
import agency.android.client.signin.redeem
import agency.android.client.talk.ConversationKey
import agency.android.client.talk.messageInput
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.Collections
import org.junit.Assert.*
import org.junit.Test

/**
 * The transport sends a write only to a method and a path that `WRITE_ROUTES` names. Each listed write is sent by its own client over HTTP to a loopback node and is seen there as that
 * method and that path and no other; every other method on a listed path, every path that is not listed and a body that does not fit the method are refused before anything is sent.
 *
 * Hand mutants of the check (`requireSendable`, `WRITE_ROUTES`, and the call in `HttpNodeTransport.send`), each applied in place with the node tests run, and the test that kills it:
 *
 * | mutant | killed by |
 * |---|---|
 * | the route line of `requireSendable` removed (any write passes) | [anyWriteToAPathThatIsNotListedIsRefusedBeforeAnythingIsSent], [aListedPathRefusesEveryOtherWriteMethod] |
 * | a route's method is not compared | [aListedPathRefusesEveryOtherWriteMethod] |
 * | `any` is `all` (a write has to be every route) | each `aListedWrite...` test |
 * | a GET has to be a route | every read through the real transport |
 * | the body rule removed, or a DELETE needs a body, or a PUT needs none | [aBodyGoesWithAPostAndAPutAndWithNoOtherMethod], [aListedWriteDetach], [aListedWriteAttach] |
 * | the origin guard loses its `/` test or its `//` test | [aPathThatNamesAnotherOriginIsRefusedBeforeAnythingIsSent] |
 * | one of the eighteen routes removed | the `aListedWrite...` test of that route, and [theListIsTheEighteenWritesThatAreTested] |
 * | a route added for another method of a listed path | [aListedPathRefusesEveryOtherWriteMethod], [theListIsTheEighteenWritesThatAreTested] |
 * | the method of the plugin switch is PUT | [aListedWritePluginSwitch] |
 * | an exact path matched by its start | [anyWriteToAPathThatIsNotListedIsRefusedBeforeAnythingIsSent] |
 * | a path form matched by a part of it | [anyWriteToAPathThatIsNotListedIsRefusedBeforeAnythingIsSent] |
 * | the org or the team of a team path takes any text | [anIdOfTheTeamPathIsAtMostFortyCharacters], [anyWriteToAPathThatIsNotListedIsRefusedBeforeAnythingIsSent] |
 * | the name of a talk takes one more character | [theNameOfATalkIsAtMostOneHundredAndTwentyCharacters] |
 * | the transport does not call the check, or calls it after the body is written | the refusal tests (the node is never reached) |
 */
class ListedWritesTest {
    @Test fun aListedWriteRedeem() = assertSent(REDEEM) { _, address ->
        redeem(HttpNodeTransport(address), "c".repeat(43), "v".repeat(43), release)
    }

    @Test fun aListedWriteDeviceRequest() = assertSent(DEVICE_REQUEST) { client, _ ->
        val request = decode<DeviceList>(fixture("device-list-p256")).requests.single()
        client.requestHardwareDevice("Android", PairingIdentity(request.publicKey, request.deviceId, request.pairingCode))
    }

    @Test fun aListedWriteDeviceChange() = assertSent(DEVICE_CHANGE) { client, _ -> client.deviceChanges().send("{}") }

    @Test fun aListedWritePluginSwitch() = assertSent(PLUGIN_SWITCH) { client, _ -> client.pluginSwitches().switch("maintenance", true) }

    @Test fun aListedWriteAttach() = assertSent(ATTACH) { client, _ -> client.organizations().unitPage.pluginWrites!!.attach("acme", "app", "maintenance", AttachInput()) }

    @Test fun aListedWriteDetach() = assertSent(DETACH) { client, _ -> client.organizations().unitPage.pluginWrites!!.detach("acme", "app", "maintenance") }

    @Test fun aListedWriteTargetSet() = assertSent(TARGET_SET) { client, _ -> client.organizations().unitPage.targets!!.set("acme", "app", "activation", "41.5", "2027-03-31") }

    @Test fun aListedWriteTargetClear() = assertSent(TARGET_CLEAR) { client, _ -> client.organizations().unitPage.targets!!.clear("acme", "app", "activation") }
    @Test fun aListedWriteKpiAdd() = assertSent(KPI_ADD) { client, _ ->
        client.organizations().unitPage.kpiAdds!!.add("acme", NewKpi("Sign-ups", NewKpiUnit.COUNT, true))
    }

    @Test fun aListedWriteTalkCustody() = assertSent(TALK_CUSTODY) { client, _ -> client.organizations().unitPage.talkCustody!!.set("acme", "app", true) }

    @Test fun aListedWriteOutcomeNumber() = assertSent(OUTCOME_NUMBER) { client, _ ->
        client.organizations().unitPage.outcomeNumbers!!.enter("acme", NumberInput("revenue", java.time.LocalDate.of(2026, 12, 4), java.math.BigDecimal("12.5")))
    }

    @Test fun aListedWriteClaimLink() = assertSent(CLAIM_LINK) { client, _ -> client.seatClaims().makeLink("acme", "finance", "carol@example.com") }

    @Test fun aListedWriteClaimConfirm() = assertSent(CLAIM_CONFIRM) { client, _ -> client.seatClaims().confirm("acme.finance", "3f2a-9c01-77be") }

    @Test fun aListedWriteClaimReject() = assertSent(CLAIM_REJECT) { client, _ -> client.seatClaims().reject("acme.finance") }

    @Test fun aListedWriteDecision() = assertSent(DECISION) { client, _ ->
        client.sendDecision(SignedDecisionSubmission("""{"body":{"kind":"answer","org":"acme","team":"app"}}"""))
    }

    @Test fun aListedWriteMessage() = assertSent(MESSAGE) { client, _ -> client.conversations().send(messageInput) }

    @Test fun aListedWriteTalkSearch() = assertSent(TALK_SEARCH) { client, _ -> client.conversations().search("word") }

    @Test fun aListedWriteReadMark() = assertSent(READ_MARK) { client, _ -> client.conversations().markRead(ConversationKey("acme", "app", "Agent_1"), "entry-1") }

    @Test fun theListIsTheEighteenWritesThatAreTested() {
        assertEquals(LISTED.size, WRITE_ROUTES.size)
        for (route in WRITE_ROUTES) {
            val named = LISTED.filter { (method, path) -> route.method == method && route.isPath(path) }
            assertEquals("${route.method}", 1, named.size)
        }
        for ((method, path) in LISTED) assertEquals("$method $path", 1, WRITE_ROUTES.count { it.method == method && it.isPath(path) })
    }

    @Test fun aListedPathRefusesEveryOtherWriteMethod() = withNode { node, transport ->
        for ((listed, path) in LISTED) for (method in listOf(HttpMethod.POST, HttpMethod.PUT, HttpMethod.DELETE)) {
            if (LISTED.contains(method to path)) continue
            assertRefused("$method $path (listed for $listed)", transport, method, path)
        }
        assertEquals(emptyList<String>(), node.requests)
    }

    @Test fun anyWriteToAPathThatIsNotListedIsRefusedBeforeAnythingIsSent() = withNode { node, transport ->
        for (path in UNLISTED_PATHS) for (method in listOf(HttpMethod.POST, HttpMethod.PUT, HttpMethod.DELETE)) assertRefused("$method $path", transport, method, path)
        assertEquals(emptyList<String>(), node.requests)
    }

    @Test fun aPathThatNamesAnotherOriginIsRefusedBeforeAnythingIsSent() = withNode { node, transport ->
        for (path in listOf("//evil.example/api/about", "//evil.example/app/redeem", "https://evil.example/app/redeem", "api/about", "app/redeem", "", " /api/about")) {
            for (method in HttpMethod.entries) assertRefused("$method $path", transport, method, path)
        }
        assertEquals(emptyList<String>(), node.requests)
    }

    @Test fun aBodyGoesWithAPostAndAPutAndWithNoOtherMethod() = withNode { node, transport ->
        for ((method, path) in LISTED) {
            val other = if (method == HttpMethod.DELETE) "{}" else null
            assertEquals("$method $path", Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.send(method, path, emptyMap(), other) }.reason)
        }
        assertEquals(Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.send(HttpMethod.GET, "/api/about", emptyMap(), "{}") }.reason)
        assertEquals(emptyList<String>(), node.requests)
    }

    @Test fun theNameOfATalkIsAtMostOneHundredAndTwentyCharacters() = withNode { node, transport ->
        val within = "/api/orgs/acme/teams/app/conversations/${"a".repeat(120)}/read"
        val beyond = "/api/orgs/acme/teams/app/conversations/${"a".repeat(121)}/read"
        assertRefused("beyond", transport, HttpMethod.POST, beyond)
        assertEquals(emptyList<String>(), node.requests)
        assertEquals(200, transport.send(HttpMethod.POST, within, emptyMap(), "{}").status)
        assertEquals(listOf("POST $within"), node.requests)
    }

    @Test fun anIdOfTheTeamPathIsAtMostFortyCharacters() = withNode { node, transport ->
        assertRefused("org", transport, HttpMethod.POST, "/api/orgs/${"a".repeat(41)}/teams/app/envelopes")
        assertRefused("team", transport, HttpMethod.POST, "/api/orgs/acme/teams/${"a".repeat(41)}/envelopes")
        assertEquals(emptyList<String>(), node.requests)
        assertEquals(200, transport.send(HttpMethod.POST, "/api/orgs/${"a".repeat(40)}/teams/${"b".repeat(40)}/envelopes", emptyMap(), "{}").status)
        assertEquals(1, node.requests.size)
    }

    @Test fun aWriteClientThatNamesAPathOfItsOwnIsRefusedBeforeItsWriteIsSent() = withNode { node, transport ->
        val channel = object : WriteChannel {
            override fun session(): NodeResponse = transport.exchange("/api/session", emptyMap(), null)
            override fun send(method: HttpMethod, path: String, token: String, body: String?): NodeResponse = transport.send(method, path, mapOf("x-agency-token" to token), body)
        }
        for (method in listOf(HttpMethod.POST, HttpMethod.PUT)) {
            assertEquals("$method", Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { AccountWrite(channel).send(method, "/api/orgs/acme/teams/app/anything", "{}") }.reason)
        }
        assertEquals(Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { AccountWrite(channel).send(HttpMethod.DELETE, "/api/devices/changes", null) }.reason)
        // The write token is read for each attempt, and nothing else was asked of the node.
        assertTrue(node.requests.toString(), node.requests.all { it == "GET /api/session" })
    }

    @Test fun theAdmittedTransportRefusesAnUnlistedWriteBeforeItsCredentialLeaves() = withNode { node, _ ->
        val admitted = AdmittedTransport(HttpNodeTransport(node.address), "fixture.token")
        assertEquals(Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { admitted.exchange("/api/unlisted", emptyMap(), "{}") }.reason)
        assertEquals(Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { admitted.send(HttpMethod.DELETE, "/api/devices/changes", emptyMap(), null) }.reason)
        assertEquals(emptyList<String>(), node.requests)
        assertEquals(200, admitted.exchange("/api/devices/changes", emptyMap(), "{}").status)
        assertEquals(listOf("POST /api/devices/changes"), node.requests)
    }
}

private val REDEEM = HttpMethod.POST to "/app/redeem"
private val DEVICE_REQUEST = HttpMethod.POST to "/api/devices/requests"
private val DEVICE_CHANGE = HttpMethod.POST to "/api/devices/changes"
private val PLUGIN_SWITCH = HttpMethod.POST to "/api/plugins/maintenance/on"
private val ATTACH = HttpMethod.PUT to "/api/orgs/acme/units/app/plugins/maintenance"
private val DETACH = HttpMethod.DELETE to "/api/orgs/acme/units/app/plugins/maintenance"
private val OUTCOME_NUMBER = HttpMethod.POST to "/api/orgs/acme/outcomes/observations"
private val DECISION = HttpMethod.POST to "/api/orgs/acme/teams/app/envelopes"
private val MESSAGE = HttpMethod.POST to "/api/orgs/acme/teams/app/messages"
private val TALK_SEARCH = HttpMethod.POST to "/api/conversations/search"
private val READ_MARK = HttpMethod.POST to "/api/orgs/acme/teams/app/conversations/Agent_1/read"
private val TARGET_SET = HttpMethod.POST to "/api/orgs/acme/units/app/targets"
private val TARGET_CLEAR = HttpMethod.POST to "/api/orgs/acme/units/app/targets/clear"
private val KPI_ADD = HttpMethod.POST to "/api/orgs/acme/kpis"
private val TALK_CUSTODY = HttpMethod.POST to "/api/orgs/acme/teams/app/talk-custody"
private val CLAIM_LINK = HttpMethod.POST to "/api/orgs/acme/seats/finance/claim-link"
private val CLAIM_CONFIRM = HttpMethod.POST to "/api/claims/acme.finance/confirm"
private val CLAIM_REJECT = HttpMethod.POST to "/api/claims/acme.finance/reject"
private val LISTED = listOf(REDEEM, DEVICE_REQUEST, DEVICE_CHANGE, PLUGIN_SWITCH, ATTACH, DETACH, TARGET_SET, TARGET_CLEAR, KPI_ADD, TALK_CUSTODY, OUTCOME_NUMBER, DECISION, MESSAGE, TALK_SEARCH, READ_MARK, CLAIM_LINK, CLAIM_CONFIRM, CLAIM_REJECT)

/** Paths close to a listed one, and paths of the node that no write is sent to: a query, an extra or a missing segment, an escape, a dot segment, a case, a form of an id that is not one. */
private val UNLISTED_PATHS = listOf(
    "/", "/api", "/api/about", "/api/me", "/api/session", "/api/decisions", "/api/plugins", "/api/devices", "/api/unlisted",
    "/app/redeem/", "/app/redeem?x=1", "/app/redeem#x", "/app/redeem/x", "/app/callback", "/x/app/redeem", "/App/redeem",
    "/api/devices/requests/", "/api/devices/requests?x=1", "/api/devices/requests/x", "/api/devices/changes/", "/api/devices/changes?x=1", "/api/devices/changes#x", "/api/devices/changes/x",
    "/api/devices/requests/../changes", "/x/api/devices/changes", "/api/devices/changes\n",
    "/api/plugins/p/toggle", "/api/plugins/p/ON", "/api/plugins/P/on", "/api/plugins/p/on/x", "/api/plugins/p/on?x=1", "/api/plugins//on", "/api/plugins/../on", "/x/api/plugins/p/on",
    "/api/orgs/acme/units/app/plugins", "/api/orgs/acme/units/app/plugins/p/x", "/api/orgs/acme/units/app/plugins/p?x=1", "/api/orgs/acme/units/../plugins/p",
    "/api/orgs/acme/units/app/target", "/api/orgs/acme/units/app/targets/", "/api/orgs/acme/units/app/targets?x=1", "/api/orgs/acme/units/app/targets/clear/",
    "/api/orgs/acme/teams/app/talk-custody/", "/api/orgs/acme/teams/app/talk-custody?x=1", "/api/orgs/acme/units/app/talk-custody", "/api/orgs/acme/teams/../talk-custody",
    "/api/claims", "/api/claims/acme/confirm", "/api/claims/acme.finance", "/api/claims/acme.finance/confirm/", "/api/claims/acme.finance/confirm?x=1", "/api/claims/acme.finance.x/confirm",
    "/api/claims/../reject", "/api/claims/acme.finance/approve", "/api/orgs/acme/seats/finance/claim-link/", "/api/orgs/acme/seats/finance/claim-link?x=1", "/api/orgs/acme/seats/../claim-link",
    "/api/orgs/acme/seats/Finance/claim-link", "/api/orgs/acme/seats/finance", "/x/api/claims/acme.finance/reject",
    "/api/orgs/acme/kpi", "/api/orgs/acme/kpis/", "/api/orgs/acme/kpis?x=1", "/api/orgs/acme/kpis/signups", "/api/orgs/../kpis", "/api/orgs/Acme/kpis",
    "/api/orgs/acme/units/app/targets/remove", "/api/orgs/acme/units/app/targets/clear?x=1", "/api/orgs/acme/units/../targets", "/api/orgs/acme/units/App/targets",
    "/api/orgs/acme/outcomes", "/api/orgs/acme/outcomes/observations/", "/api/orgs/acme/outcomes/observations?kpi=x", "/api/orgs/acme/outcomes/observations/x", "/api/orgs/acme/outcomes/observation",
    "/api/orgs/acme/outcomes/readings", "/api/orgs/acme/outcomes/../observations", "/api/orgs/acme/x/outcomes/observations", "/api/orgs/Acme/outcomes/observations", "/api/orgs//outcomes/observations",
    "/api/orgs/acme%2Fx/outcomes/observations", "/api/orgs/a.b/outcomes/observations", "/x/api/orgs/acme/outcomes/observations", "/api/orgs/acme/outcomes/observations\n",
    "/api/orgs/acme/teams/app/envelopes/", "/api/orgs/acme/teams/app/envelopes?x=1", "/api/orgs/acme/teams/app/envelopes/x", "/api/orgs/acme/teams/app/envelope", "/api/orgs/acme/teams/app/view",
    "/api/orgs/acme/teams/app/%65nvelopes", "/api/orgs/acme/teams/../envelopes", "/api/orgs/acme/teams/app/x/envelopes", "/api/orgs/acme/envelopes", "/api/orgs/acme/teams//envelopes",
    "/api/orgs/Acme/teams/app/envelopes", "/api/orgs/acme/teams/App/envelopes", "/api/orgs/acme%2Fx/teams/app/envelopes", "/api/orgs/-acme/teams/app/envelopes", "/x/api/orgs/acme/teams/app/envelopes",
    "/api/orgs/acme/teams/app/envelopes\n", "/api/orgs/a.b/teams/app/envelopes",
    "/api/orgs/acme/teams/app/messages/", "/api/orgs/acme/teams/app/messages?x=1", "/api/orgs/acme/teams/app/messages/x", "/api/orgs/acme/teams/app/message", "/api/orgs/acme/teams/../messages",
    "/api/orgs/acme/teams/app/conversations", "/api/orgs/acme/teams/app/conversations/", "/api/orgs/acme/teams/app/conversations/Agent_1", "/api/orgs/acme/teams/app/conversations/Agent_1/unread",
    "/api/orgs/acme/teams/app/conversations/Agent_1/read/", "/api/orgs/acme/teams/app/conversations/Agent_1/read/x", "/api/orgs/acme/teams/app/conversations/Agent_1/read?x=1",
    "/api/orgs/acme/teams/app/conversations/Agent_1/Read", "/api/orgs/acme/teams/app/conversations//read", "/api/orgs/acme/teams/app/conversations/-a/read", "/api/orgs/acme/teams/app/conversations/_a/read",
    "/api/orgs/acme/teams/app/conversations/a%2Fb/read", "/api/orgs/acme/teams/app/conversations/a/b/read", "/api/orgs/acme/teams/app/conversations/../read", "/api/orgs/acme/teams/../conversations/a/read",
    "/api/orgs/acme/teams/app/conversations/a.b/read", "/x/api/orgs/acme/teams/app/conversations/a/read",
    "/api/conversations", "/api/conversations/", "/api/conversations/search/", "/api/conversations/search?q=x", "/api/conversations/search/x", "/api/conversations/read", "/x/api/conversations/search",
)

private class Node(val server: HttpServer) {
    /** Every request the node received, as `METHOD path`, in the order it came. */
    val requests: MutableList<String> = Collections.synchronizedList(mutableListOf())
    val address: NodeAddress get() = NodeAddress.parse("http://127.0.0.1:${server.address.port}")
}

private const val ABOUT = """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":["deviceCustody","agentMessages","conversationSearch","conversationUnread","targetChanges","talkCustodyChanges","kpiChanges"]}"""

/** A loopback node on a port of its own that answers each path with the answer its client needs to go on to the write, and everything else with `{}`. */
private fun withNode(test: (Node, HttpNodeTransport) -> Unit) {
    val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val node = Node(server)
    server.createContext("/") { call ->
        node.requests += "${call.requestMethod} ${call.requestURI.rawPath}"
        call.reply(200, when (call.requestURI.rawPath) {
            "/api/about" -> ABOUT
            "/api/me" -> fixture("me")
            "/api/session" -> """{"writeToken":"fixture-write","now":"2026-01-01T00:00:00Z"}"""
            else -> "{}"
        })
    }
    server.start()
    try { test(node, HttpNodeTransport(node.address)) } finally { server.stop(0) }
}

/** The write is made by its own client through the real transport, and the node saw that one write, as that method on that path. */
private fun assertSent(write: Pair<HttpMethod, String>, drive: (NodeClient, NodeAddress) -> Unit) = withNode { node, _ ->
    // The answer of the node is `{}` for the write, which a client may not take as the answer it wants: what is asked here is only what was sent.
    try { drive(NodeClient(node.address, release), node.address) } catch (_: Exception) { /* The answer is not what is checked. */ }
    val writes = node.requests.filter { !it.startsWith("GET ") }
    assertEquals(listOf("${write.first} ${write.second}"), writes)
}

private fun assertRefused(what: String, transport: HttpNodeTransport, method: HttpMethod, path: String) {
    // The body that fits the method, so that what refuses the request is its method and path and not its body.
    val body = if (method == HttpMethod.POST || method == HttpMethod.PUT) "{}" else null
    assertEquals(what, Failure.INVALID_INPUT, assertThrows(what, NodeFailure::class.java) { transport.send(method, path, emptyMap(), body) }.reason)
}

private fun HttpExchange.reply(status: Int, body: String) {
    val bytes = body.toByteArray(Charsets.UTF_8)
    responseHeaders.add("Content-Type", "application/json")
    sendResponseHeaders(status, bytes.size.toLong())
    responseBody.use { it.write(bytes) }
}
