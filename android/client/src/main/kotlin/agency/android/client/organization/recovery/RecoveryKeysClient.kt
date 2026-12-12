package agency.android.client.organization.recovery

import agency.android.client.inbox.Me
import agency.android.client.node.*
import agency.android.client.organization.state.wireInstant
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*

/**
 * `GET /api/me` read for the recovery key of each org the node holds the root key of: only the org's root node can say, and only to its owner, so an org that is not the viewer's root is not
 * listed, and a guest is not asked. What is read is checked, not trusted: a `recoveryKey` that is not `{ isSet: boolean }` is a node that did not say, and one odd org does not take the
 * others away. It never carries the key, its fingerprint or its words.
 */
internal class RecoveryKeysClient(viewer: Me, private val get: (String) -> NodeResponse) : RecoveryKeysSource {
    private val allowed = !viewer.isGuest

    override fun read(): RecoveryKeysRead = try {
        if (!allowed) RecoveryKeysRead.Denied else answer(get("/api/me"))
    } catch (failure: NodeFailure) { RecoveryKeysRead.Failed(failure.reason) }

    private fun answer(response: NodeResponse): RecoveryKeysRead = when (response.status) {
        in 200..299 -> RecoveryKeysRead.Ready(keysOf(response.body))
        in 300..399, 401 -> RecoveryKeysRead.Failed(Failure.NOT_ADMITTED)
        else -> RecoveryKeysRead.Failed(Failure.REJECTED)
    }

    private fun keysOf(body: String): List<OrgRecoveryKey> {
        val orgs = decode<JsonObject>(body)["orgs"] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
        return orgs.mapNotNull { element ->
            val org = element as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
            if (org.flag("isRoot") != true) return@mapNotNull null
            val id = org.text("id") ?: throw NodeFailure(Failure.INVALID_RESPONSE)
            val label = org.text("label") ?: throw NodeFailure(Failure.INVALID_RESPONSE)
            val said = org["recoveryKey"] as? JsonObject
            val state = when (said?.flag("isSet")) { true -> RecoveryKeyState.MADE; false -> RecoveryKeyState.NOT_MADE; null -> RecoveryKeyState.NOT_KNOWN }
            val madeAt = said?.text("madeAt")?.takeIf { state == RecoveryKeyState.MADE && wireInstant(it) != null }
            OrgRecoveryKey(id, shownLabel(label), state, madeAt)
        }
    }

    private fun JsonObject.flag(key: String): Boolean? = (this[key] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull
    private fun JsonObject.text(key: String): String? = (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content
}
