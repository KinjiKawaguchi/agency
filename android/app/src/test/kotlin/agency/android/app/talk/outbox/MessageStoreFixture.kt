package agency.android.app.talk.outbox

import agency.android.app.enrollment.KeyScope
import agency.android.app.signing.derToRaw
import agency.android.app.enrollment.encodedPoint
import java.security.KeyPairGenerator
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import kotlinx.serialization.json.*
import uniffi.agency_client_protocol.prepareMessage

internal class MessageStoreFixture {
    val scope = KeyScope("http://127.0.0.1:4700", "alice")
    private val pair = KeyPairGenerator.getInstance("EC").apply {
        initialize(ECGenParameterSpec("secp256r1"))
    }.generateKeyPair()
    val publicKey = encodedPoint(pair.public as ECPublicKey)

    fun entry(id: String = "0123456789abcdef0123456789abcdef", account: String = "alice",
        text: String = "Please check 日本語 😀", phase: MessagePhase = MessagePhase.QUEUED): KeptMessage {
        val body = buildJsonObject {
            put("id", id); put("org", "acme"); put("team", "app"); put("to", "worker-7")
            put("account", account); put("text", text); put("at", "2026-12-04T00:00:00Z")
        }
        val document = prepareMessage(body.toString(), "approved-android", publicKey).use { prepared ->
            val der = Signature.getInstance("SHA256withECDSA").apply {
                initSign(pair.private); update(prepared.signingText())
            }.sign()
            prepared.completed(Base64.getEncoder().encodeToString(derToRaw(der)))
        }
        return KeptMessage(publicKey, document, "Worker", phase)
    }
}
