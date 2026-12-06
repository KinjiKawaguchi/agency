package agency.android.app.admission.browser

import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.talk.*

internal class AdmittedTalkFixture {
    val address = NodeAddress.parse("https://example.test")
    val store = MemoryCredentials()
    val lifecycle = CredentialLifecycle(store)
    val lease = lifecycle.begin(address)
    val active = AdmittedHomeNode(lease, lifecycle, "alice")
    val first = FakeConversations("first")
    init { install(first) }
    fun install(api: FakeConversations) {
        val node = object : HomeNode by FakeNode(), ConversationHomeNode {
            override fun conversations(): Conversations { api.onResolve(); return api }
        }
        active.install(node, KeptCredential(address, "alice", "fixture.${api.label}"))
    }
    fun open(): Conversations = (active as? ConversationHomeNode ?: error("Admitted talk is missing")).conversations()
}

internal class FakeConversations(val label: String) : Conversations {
    override var account = "alice"
    override var isGuest = false
    override var available = true
    override var canSearch = true
    override var canMarkRead = true
    var calls = emptyList<String>()
    var before: () -> Unit = {}
    var onResolve: () -> Unit = {}
    var outcome: MessageSendResult = MessageSendResult.Accepted
    var sent: SignedMessageSubmission? = null
    private fun called(value: String) { calls = calls + value; before() }
    override fun list(): ConversationList { called("list"); return ConversationList(emptyList(), listOf(UnreadTeam(label, "app"))) }
    override fun search(query: String): ConversationList { called("search:$query"); return ConversationList(emptyList(), listOf(UnreadTeam(label, "app"))) }
    override fun conversation(key: ConversationKey): Conversation {
        called("conversation:$key")
        return Conversation(key.org, key.team, "App", key.talkWith, label, false, emptyList())
    }
    override fun markRead(key: ConversationKey, through: String): ReadMarked { called("mark:$key:$through"); return ReadMarked(7) }
    override fun send(submission: SignedMessageSubmission): MessageSendResult {
        called("send"); sent = submission; return outcome
    }
}

internal val talkKey = ConversationKey("acme", "app", "worker")
internal fun talkSubmission() = SignedMessageSubmission("""{"body":{"org":"acme","team":"app","account":"alice","to":"worker"},"signer":"device","signature":"fixture"}""")
