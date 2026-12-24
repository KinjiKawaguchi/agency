package agency.android.app.decisions

import agency.android.app.enrollment.*
import agency.android.app.signing.derToRaw
import agency.android.client.inbox.*
import agency.android.inbox.decision.*
import agency.android.inbox.item.*
import java.security.KeyPairGenerator
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import java.util.Base64
import java.util.UUID
import kotlinx.serialization.json.*
import uniffi.agency_client_protocol.prepareEnvelope

internal class OutboxFixture(private val request: String = "r-20260101-000000-abcd", val at: Instant = Instant.parse("2026-12-02T00:00:00Z")) {
    val scope = KeyScope("http://127.0.0.1:4700", "alice")
    val session = "session-1"
    val clock = Clock.fixed(at, ZoneOffset.UTC)
    private val pair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
    val publicKey = encodedPoint(pair.public as ECPublicKey)
    val item = RequestItem(RequestKey("acme", "app", request),
        Request(request, "proposal", "Add a second agent", "Background", "alice", at.toString(),
            listOf(RequestOption("yes", "Approve", true), RequestOption("no", "Decline", false)),
            AnswerWith("answer", request), emptyList()),
        "Acme", "App", emptyList(), "alice", "alice", true, SnapshotSource("local"))
    val draft = ItemDraft(item.key, "yes", "Approved")
    val command = DecisionCommand(DecisionScope(scope.origin, scope.account), session, UUID.randomUUID().toString(),
        checkNotNull(item.response(draft)), DecisionNotes(item.request.title, "Approve"))
    val recent = RecentDecision(command, item, draft)
    val document = signedDocument()
    val kept = KeptDecision.signed(recent, document, publicKey)

    private fun signedDocument(): String {
        val body = buildJsonObject {
            put("id", command.id.replace("-", "")); put("kind", "answer"); put("org", "acme"); put("team", "app")
            put("target", item.request.answerWith.target); put("account", scope.account); put("at", at.toString())
            putJsonObject("payload") { put("text", draft.text); put("choice", "yes") }
        }
        return prepareEnvelope(body.toString(), "approved-android", publicKey).use { prepared ->
            // The app's own conversion: the node takes only the low s (docs/protocol.md).
            val der = Signature.getInstance("SHA256withECDSA").apply {
                initSign(pair.private); update(prepared.signingText())
            }.sign()
            prepared.completed(Base64.getEncoder().encodeToString(derToRaw(der)))
        }
    }
}

internal class MemoryDecisionStore : DecisionStore {
    var entries = emptyList<KeptDecision>()
    var fail = false
    override fun removeHome(origin: String) {
        if (fail) throw OutboxUnavailable()
        entries = entries.filterNot { it.scope.origin == origin }
    }
    override fun remove(scope: KeyScope) = write(scope, emptyList())
    override fun read(scope: KeyScope) = entries.filter { it.scope == scope }
    override fun write(scope: KeyScope, entries: List<KeptDecision>) {
        if (fail) throw OutboxUnavailable()
        this.entries = this.entries.filterNot { it.scope == scope } + entries
    }
    override fun update(scope: KeyScope, change: (List<KeptDecision>) -> List<KeptDecision>) = write(scope, change(read(scope)))
}
