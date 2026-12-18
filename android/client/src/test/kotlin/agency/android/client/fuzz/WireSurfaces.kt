package agency.android.client.fuzz

import agency.android.client.about as goodAbout
import agency.android.client.fixture
import agency.android.client.held.HeldApprovalResult
import agency.android.client.held.HeldTermsResult
import agency.android.client.inbox.InboxSnapshot
import agency.android.client.inbox.explanation.Explanation
import agency.android.client.inbox.explanation.Part
import agency.android.client.inbox.explanation.partRows
import agency.android.client.inbox.explanation.readExplanation
import agency.android.client.inbox.explanation.searchTexts
import agency.android.client.inbox.places.placesFrom
import agency.android.client.node.*
import agency.android.client.organization.outcomes.NumberHistoryRead
import agency.android.client.organization.outcomes.NumberInput
import agency.android.client.organization.outcomes.NumberWrite
import agency.android.client.organization.outcomes.replacedIn
import agency.android.client.pairing.PairingIdentity
import agency.android.client.pairing.pairingStatus
import agency.android.client.release
import agency.android.client.signin.redeem
import agency.android.client.talk.ConversationKey
import agency.android.client.text.hasHidden
import agency.android.client.text.shownLabel
import agency.android.client.text.shownText
import agency.android.client.text.trimNodeWhitespace
import java.io.File
import java.math.BigDecimal
import java.time.LocalDate
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.*

/**
 * One way the client reads what a node sends: the real call of the client, with a transport that answers every path with a good fixture except the one
 * under test, which gets the case's bytes (as the real transport makes a string of them) and a status. [fixtures] are good answers for it.
 */
internal class Surface(
    val name: String,
    val fixtures: () -> List<Tree>,
    /** The status of the answer under test; `null` for any of the statuses a node may send. */
    val status: Int? = null,
    /** Whether the client may refuse the answer: `false` for a call that gives a value whatever came (a refused decision is a reply, with no reason). */
    val canRefuse: Boolean = true,
    val run: (body: String, status: Int) -> Any?,
)

private const val ME = "GET /api/me"
private const val HANDLE = "Abc_123-xyz"
private const val HELD_TERMS = "GET /api/orgs/acme/root-changes/$HANDLE/approval"
private const val HELD_APPROVE = "POST /api/orgs/acme/root-changes/$HANDLE/approve"
private const val PLACES = """[{"id":"intro","heading":"Introduction"},{"id":"plan-2","heading":"The plan"}]"""
private const val VIEW = "GET /api/orgs/acme/teams/app/view"
private const val DECISIONS = "GET /api/decisions?limit=20"
private const val CONVERSATIONS = "GET /api/conversations"
private const val SEARCH = "POST /api/conversations/search"
private const val ONE_CONVERSATION = "GET /api/orgs/acme/teams/app/conversations/Agent_1"
private const val READ = "POST /api/orgs/acme/teams/app/conversations/Agent_1/read"
private const val DEVICE_REQUEST = "POST /api/devices/requests"
private const val ENVELOPES = "POST /api/orgs/acme/teams/app/envelopes"
private const val NUMBER_HISTORY = "GET /api/orgs/acme/outcomes/observations?kpi=revenue&limit=100"
private const val NUMBER_ENTRY = "POST /api/orgs/acme/outcomes/observations"

private val agentRow = """{"org":"acme","team":"app","teamLabel":"App","talkWith":"Agent_1","label":"Agent","isAwaitingReply":true,"unread":2,"last":{"at":"2026-01-01T00:00:00Z","kind":"reply","text":"Hello"}}"""
private val entryRow = """{"id":"reply-1","at":"2026-01-01T00:00:00Z","kind":"reply","text":"Hello","inReplyTo":[]}"""
private val listBody = """{"agents":[$agentRow],"unavailable":[{"org":"acme","team":"site"}]}"""
private val conversationBody = """{"org":"acme","team":"app","teamLabel":"App","talkWith":"Agent_1","label":"Agent","isAwaitingReply":false,"entries":[$entryRow]}"""
private val aboutBody = """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":["deviceCustody","richRequests","agentMessages","conversationSearch","conversationUnread"],"oldestApp":{"android":"0.0.1"}}"""
private val envelope = """{"body":{"kind":"answer","org":"acme","team":"app"},"signature":"s"}"""
private const val REFUSED_LOG = """{"entries":[{"id":"00000000000000000000000000000009","org":"acme","team":"app","kind":"answer","target":"r-1","title":"Release","text":"","decidedAt":"2026-11-24T12:00:00Z","state":{"kind":"refused","message":"not a member"}}]}"""
private val key = ConversationKey("acme", "app", "Agent_1")
private const val NUMBER_ENTRY_BODY = """{"kpi":"revenue","date":"2026-12-04","value":12.5,"source":{"kind":"manual"},"enteredAt":"2026-12-04T09:00:00Z","enteredBy":"owner"}"""
private val numberHistoryBody = """[$NUMBER_ENTRY_BODY,{"kpi":"revenue","date":"2026-12-03","value":10,"source":{"kind":"connector","name":"delivery"},"enteredAt":"2026-12-03T09:00:00Z","enteredBy":"owner","note":"n"}]"""

/** The answer of a node that is well: what every path but the one under test says. */
private fun good(path: String): String = when (path) {
    "GET /api/about" -> aboutBody
    ME -> fixture("me")
    VIEW -> fixture("team-snapshot-local")
    DECISIONS -> fixture("decision-log")
    "GET /api/devices" -> fixture("device-list")
    "GET /api/session" -> fixture("session")
    DEVICE_REQUEST -> String(hardwareDeviceRequest().bytes(), Charsets.UTF_8)
    ENVELOPES -> fixture("decision-result")
    CONVERSATIONS, SEARCH -> listBody
    ONE_CONVERSATION -> conversationBody
    READ -> """{"unread":0}"""
    else -> "{}"
}

private fun client(target: String, body: String, status: Int): NodeClient = NodeClient(NodeTransport { path, _, posted ->
    val call = (if (posted == null) "GET " else "POST ") + path
    if (call == target) NodeResponse(status, body) else NodeResponse(200, good(call))
}, release)

private fun root(name: String): Tree = Tree.parse(File(System.getProperty("agency.fixtures"), "../$name.json").readText())
private fun client(name: String): Tree = Tree.parse(fixture(name))
private fun inline(text: String): Tree = Tree.parse(text)

private fun explanations(): List<Tree> = listOf("request-explanation.sample", "request-mock.sample", "request-mock-audio.sample").map { file ->
    (root(file) as Tree.Obj).members.first { it.first == "explanation" }.second
}

/** A team's view whose first request carries an explanation, as `richRequests` nodes send it. */
private fun viewsWithExplanation(): List<Tree> = explanations().map { explanation ->
    client("team-snapshot-local").changing(listOf(0, 0, 3, 0)) { request ->
        (request as Tree.Obj).let { Tree.Obj(it.members.filter { member -> member.first != "explanation" } + ("explanation" to explanation)) }
    }
}

/** The node's answer to a request for a device whose key is held by the hardware: the fixture, with the custody the client asks for. */
private fun hardwareDeviceRequest(): Tree = (client("device-request") as Tree.Obj).let { request ->
    Tree.Obj(request.members.filter { it.first != "custody" } + ("custody" to Tree.Str("hardware")))
}

private val identity = (client("device-request") as Tree.Obj).members.associate { (name, value) -> name to ((value as? Tree.Str)?.text ?: "") }
    .let { PairingIdentity(it.getValue("publicKey"), it.getValue("deviceId"), it.getValue("pairingCode")) }

/** What the inbox does with a snapshot: the requests it lists, who waits, and the explanation of each request. */
private fun touch(inbox: InboxSnapshot) {
    inbox.waitingPeople
    inbox.refusedLater.forEach { it.id; it.key; it.title; it.message; it.decidedAt }
    inbox.me.orgs.forEach { org -> org.teams.forEach { it.id } }
    inbox.requests.forEach {
        it.group; it.request.isOwnerTurn; it.request.isKnownKind; it.key
        touch(readExplanation(it.request.explanation, it.request.context))
    }
}

/** What a screen does with an explanation that was read: the texts it searches, the rows it lays out, and the numbers of its bars. */
private fun touch(explanation: Explanation?) {
    explanation ?: return
    explanation.searchTexts()
    explanation.partRows(true)
    explanation.partRows(false)
    explanation.parts.filterIsInstance<Part.Bars>().forEach { bars -> bars.items.forEach { bars.number(it); bars.fill(it) } }
}

internal val surfaces: List<Surface> = listOf(
    Surface("About", { listOf(inline(aboutBody)) }) { body, status -> client("GET /api/about", body, status).about() },
    Surface("Me", { listOf("me", "me-funding", "me-hides-titles", "me-home-nodes", "me-member", "me-root-changes").map(::client) }) { body, status ->
        touch(client(ME, body, status).inbox())
    },
    Surface("TeamSnapshot", { listOf(client("team-snapshot-local"), client("team-snapshot-replica")) + viewsWithExplanation() }) { body, status ->
        touch(client(VIEW, body, status).inbox())
    },
    Surface("DecisionLog", { listOf(client("decision-log"), client("decision-log-member"), inline(REFUSED_LOG)) }) { body, status ->
        touch(client(DECISIONS, body, status).inbox())
    },
    Surface("Explanation", { explanations() }) { body, _ ->
        val context = (root("request-explanation.sample") as Tree.Obj).members.first { it.first == "context" }.second.let { (it as Tree.Str).text }
        // As a request's explanation is read: the node's answer is decoded first, and text that is not JSON refuses the answer.
        val element = try { wireJson.parseToJsonElement(body) } catch (_: SerializationException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
        touch(readExplanation(element, context))
    },
    Surface("DeviceList", { listOf(client("device-list"), client("device-list-p256")) }) { body, status ->
        pairingStatus(client("GET /api/devices", body, status).devices(), "acme", identity)
    },
    Surface("DeviceRequest", { listOf(hardwareDeviceRequest()) }) { body, status ->
        client(DEVICE_REQUEST, body, status).requestHardwareDevice("Pixel", identity)
    },
    Surface("ErrorBody", { listOf(client("error")) }, status = 403) { body, status ->
        client(DEVICE_REQUEST, body, status).requestHardwareDevice("Pixel", identity)
    },
    Surface("Session", { listOf(client("session")) }) { body, status -> client("GET /api/session", body, status).decisionTime() },
    Surface("WriteToken", { listOf(client("session")) }) { body, status ->
        client("GET /api/session", body, status).requestHardwareDevice("Pixel", identity)
    },
    // The terms of a held change are text the owner signs over: a read that is not one JSON object is a failure, and what is read is one.
    Surface("HeldTerms", { listOf(inline("""{"org":"acme","version":3}""")) }) { body, status ->
        when (val read = client(HELD_TERMS, body, status).heldApprovals()!!.terms("acme", HANDLE)) {
            is HeldTermsResult.Failed -> throw NodeFailure(read.reason)
            is HeldTermsResult.Read -> check(Json.parseToJsonElement(read.json) is JsonObject) { "the terms read are not one object" }
            is HeldTermsResult.Refused -> Unit
        }
    },
    // An approval gives a value whatever came: the version the node signed in (above zero), or that it is not known; only a sign-in that ended is a failure.
    Surface("HeldApproval", { listOf(inline("""{"org":"acme","version":3}""")) }, canRefuse = false) { body, status ->
        when (val sent = client(HELD_APPROVE, body, status).heldApprovals()!!.approve("acme", HANDLE, envelope)) {
            is HeldApprovalResult.Failed -> throw NodeFailure(sent.reason)
            is HeldApprovalResult.Signed -> check(sent.version > 0) { "a version of ${sent.version} is not one" }
            is HeldApprovalResult.Refused, HeldApprovalResult.NotKnown -> Unit
        }
    },
    Surface("DecisionReply", { listOf("decision-result", "decision-result-kept", "decision-result-queued", "error").map(::client) }, canRefuse = false) { body, status ->
        client(ENVELOPES, body, status).sendDecision(SignedDecisionSubmission(envelope, "Title", "Choice"))
    },
    Surface("SignedDecisionDocument", { listOf(inline(envelope)) }) { body, _ -> SignedDecisionSubmission(body, "Title", "Choice") },
    Surface("ConversationList", { listOf(inline(listBody)) }) { body, status -> client(CONVERSATIONS, body, status).conversations().list().agents.forEach { it.key } },
    Surface("ConversationSearch", { listOf(inline(listBody)) }) { body, status -> client(SEARCH, body, status).conversations().search("agent").agents.forEach { it.key } },
    Surface("Conversation", { listOf(inline(conversationBody)) }) { body, status -> client(ONE_CONVERSATION, body, status).conversations().conversation(key) },
    Surface("ReadMarked", { listOf(inline("""{"unread":0}""")) }) { body, status -> client(READ, body, status).conversations().markRead(key, "reply-1") },
    // The history of a KPI is a list the node sends; a bad one is a failure and never an empty history (a refusal of the owner's route is a value: nothing to show).
    Surface("OutcomeNumberHistory", { listOf(inline(numberHistoryBody), inline("[]")) }) { body, status ->
        when (val read = client(NUMBER_HISTORY, body, status).organizations().unitPage.outcomeNumbers!!.history("acme", "revenue")) {
            is NumberHistoryRead.Failed -> throw NodeFailure(read.reason)
            is NumberHistoryRead.Ready -> { read.entries.forEach { it.kpi; it.date; it.value; it.enteredAt }; replacedIn(read.entries) }
            NumberHistoryRead.Denied -> Unit
        }
    },
    // An entry gives a value whatever came: the entry as the node has it, or that it is not known; only a sign-in that ended is a failure.
    Surface("OutcomeNumberEntry", { listOf(inline(NUMBER_ENTRY_BODY)) }, canRefuse = false) { body, status ->
        val input = NumberInput("revenue", LocalDate.of(2026, 12, 4), BigDecimal("12.5"))
        when (val write = client(NUMBER_ENTRY, body, status).organizations().unitPage.outcomeNumbers!!.enter("acme", input)) {
            is NumberWrite.Failed -> throw NodeFailure(write.reason)
            is NumberWrite.Done -> write.entry.let { it.kpi; it.date; it.value; it.enteredAt }
            is NumberWrite.Refused, NumberWrite.NotKnown -> Unit
        }
    },
    Surface("SignInToken", { listOf(inline("""{"token":"abc.def-123"}""")) }) { body, status ->
        redeem(NodeTransport { _, _, _ -> NodeResponse(status, body) }, "c".repeat(43), "v".repeat(43), release)
    },
    // The places a page lists are text the node passes on: a list that is wrong in part is none, never an exception.
    Surface("PagePlaces", { listOf(inline(PLACES)) }, canRefuse = false) { body, _ -> placesFrom(body)?.forEach { it.id; it.heading } },
    Surface("NodeText", { emptyList() }) { body, _ ->
        shownLabel(body); shownText(body); trimNodeWhitespace(body); hasHidden(body)
    },
)
