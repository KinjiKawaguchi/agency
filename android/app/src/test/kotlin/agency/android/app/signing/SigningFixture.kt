package agency.android.app.signing

import agency.android.app.enrollment.*
import agency.android.client.inbox.*
import agency.android.inbox.item.RequestItem
import java.security.Signature
import agency.android.inbox.item.ItemResponse
import agency.android.client.inbox.RequestKey
import java.security.KeyPairGenerator
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec

/** Software keys only exercise byte binding and callbacks, never hardware custody. */
internal class SigningFixture {
    val pair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
    val publicKey = encodedPoint(pair.public as ECPublicKey)
    val context = SigningContext(KeyScope("http://127.0.0.1:4700", "alice"), "session-1", "acme", "approved-android", publicKey)
    var current: SigningContext? = context
    var recorded: String? = publicKey
    var entry = CheckedDeviceKey(pair.private, publicKey)
    var unavailable = false
    var aliases = emptyList<String>()
    val journal = object : KeyJournal {
        override fun read(alias: String): String? { aliases = aliases + alias; return recorded }
        override fun write(alias: String, publicKey: String) { throw AssertionError("Signing must never write the journal") }
    }
    val keys = ExistingSigningKeys(journal) { alias ->
        check(alias == context.scope.alias)
        if (unavailable) throw KeyUnavailable()
        entry
    }
    val item = RequestItem(RequestKey("acme", "app", "r-20260101-000000-abcd"),
        Request("r-20260101-000000-abcd", "proposal", "Add a second agent", "Background", "alice",
            "2026-12-02T00:00:00Z", listOf(RequestOption("no", "Decline", false), RequestOption("yes", "Approve", true)),
            AnswerWith("answer", "r-20260101-000000-abcd"), emptyList()),
        "Acme", "App", emptyList(), "alice", "alice", true, SnapshotSource("local"))
    val decision = DecisionToSign(context,
        ItemResponse(RequestKey("acme", "app", "r-20260101-000000-abcd"),
            AnswerWith("answer", "r-20260101-000000-abcd"), "yes", "\u0085 Yes \n"),
        "ab".repeat(16), "2026-12-02T00:00:00Z", item)
    fun signer(authentication: suspend (Signature) -> Signature? = { it }) =
        DecisionSigner(keys, DecisionAuthentication { signature, _ -> authentication(signature) }) { current }
}
