package agency.android.app.signing

import agency.android.app.enrollment.KeyScope
import agency.android.client.text.trimNodeWhitespace
import agency.android.inbox.item.ItemResponse
import agency.android.inbox.item.RequestItem
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import uniffi.agency_client_protocol.PreparedEnvelope
import uniffi.agency_client_protocol.prepareEnvelope

/** The host changes session on reconnect, even when the account and home node are the same. */
internal data class SigningContext(
    val scope: KeyScope, val session: String, val org: String, val deviceId: String, val publicKey: String,
) {
    init { require(session.isNotBlank()) }
}

/** The host supplies one random envelope id and timestamp, then retains the completed document. */
internal data class DecisionToSign(
    val context: SigningContext, val response: ItemResponse, val id: String, val at: String, val item: RequestItem,
)

internal fun prepareDecision(decision: DecisionToSign): PreparedEnvelope {
    val response = decision.response
    require(response.key.org == decision.context.org)
    require(response.answerWith.kind in setOf("answer", "judge"))
    val body = buildJsonObject {
        put("id", decision.id)
        put("kind", response.answerWith.kind)
        put("org", response.key.org)
        put("team", response.key.team)
        put("target", response.answerWith.target)
        put("account", decision.context.scope.account)
        put("at", decision.at)
        putJsonObject("payload") {
            put("text", trimNodeWhitespace(response.text))
            response.choice?.let { put("choice", it) }
        }
    }
    return prepareEnvelope(body.toString(), decision.context.deviceId, decision.context.publicKey)
}
