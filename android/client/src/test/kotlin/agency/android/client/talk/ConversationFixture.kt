package agency.android.client.talk

import agency.android.client.fixture
import agency.android.client.release
import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*

internal val key = ConversationKey("acme", "app", "Agent_1")
internal val allCapabilities = listOf("agentMessages", "conversationSearch", "conversationUnread")
internal const val agent = """{"org":"acme","team":"app","teamLabel":"App","talkWith":"Agent_1","label":"Agent","isAwaitingReply":true}"""
internal const val entry = """{"id":"reply-1","at":"2026-01-01T00:00:00Z","kind":"reply","text":"Hello","inReplyTo":[]}"""
internal const val conversation = """{"org":"acme","team":"app","teamLabel":"App","talkWith":"Agent_1","label":"Agent","isAwaitingReply":false,"entries":[$entry]}"""
internal fun listBody(row: String = agent): String = """{"agents":[$row],"unavailable":[{"org":"acme","team":"site"}]}"""
internal fun fields(body: String, extra: String): String = body.trimEnd().dropLast(1) + "," + extra + "}"

internal fun client(
    capabilities: List<String> = allCapabilities,
    guest: Boolean = false,
    respond: (String, String?) -> NodeResponse = { _, _ -> error("No conversation call expected") },
): ConversationClient = NodeClient(NodeTransport { path, headers, body ->
    assertEquals(release.header, headers["x-agency-client"])
    assertEquals("1", headers["x-agency-client-api"])
    when (path) {
        "/api/about" -> NodeResponse(200, """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":${Json.encodeToString(capabilities)}}""")
        "/api/me" -> NodeResponse(200, if (guest) fields(fixture("me"), "\"guest\":null") else fixture("me"))
        "/api/session" -> NodeResponse(200, """{"writeToken":"fictional-write-token"}""")
        else -> {
            if (body != null) assertEquals("fictional-write-token", headers["x-agency-token"])
            else assertNull(headers["x-agency-token"])
            respond(path, body)
        }
    }
}, release).conversations()
