package agency.android.client.talk

import agency.android.client.fixture
import agency.android.client.release
import agency.android.client.node.*
import kotlinx.serialization.json.*

// Wire shape only: signature verification belongs to the platform's Rust boundary.
internal val messageDocument = """{ "signer":"android-app", "signature":"fixture-signature", "body":{
    "id":"abababababababababababababababab","org":"acme","team":"app","to":"Agent_1",
    "account":"alice","text":"A \"word\"\n二 😀","at":"2026-12-04T00:00:00Z","inReplyTo":"reply-1"} }"""
internal val messageInput get() = SignedMessageSubmission(messageDocument)
internal const val signInReason = "sign in again: this sign-in was made with a key the provider does not publish"
internal fun errorBody(reason: String): String = buildJsonObject { put("error", reason) }.toString()
internal data class MessageCall(val path: String, val headers: Map<String, String>, val body: String?)

internal class MessageNode(
    private val guest: Boolean = false, private val capabilities: List<String> = allCapabilities,
    private val account: String = "alice",
    private val session: (Int) -> NodeResponse = { NodeResponse(200, """{"writeToken":"fixture-token-$it"}""") },
    private val post: (Int) -> NodeResponse = { NodeResponse(202, "") },
) {
    val calls = mutableListOf<MessageCall>()
    private var sessions = 0
    private var writes = 0
    fun open(): ConversationClient = NodeClient(NodeTransport { path, headers, body ->
        calls.add(MessageCall(path, headers, body))
        when (path) {
            "/api/about" -> NodeResponse(200, """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":${Json.encodeToString(capabilities)}}""")
            "/api/me" -> NodeResponse(200, fixture("me").replace("alice", account).let { if (guest) fields(it, "\"guest\":null") else it })
            "/api/session" -> session(++sessions)
            else -> post(++writes)
        }
    }, release).conversations()
}
