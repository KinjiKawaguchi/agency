package agency.android.client.organization.changes

import agency.android.client.inbox.Me
import agency.android.client.inbox.RootChange
import agency.android.client.node.*
import kotlinx.serialization.json.*

/** A held change's handle as the node gives it: 32 random bytes as unpadded base64url, or less. */
private val HANDLE_FORM = Regex("[A-Za-z0-9_-]{1,64}")

/** What the node says of the changes that wait for the root key. [Denied] is its no, or the app's: the caller is not the owner of this org's root. */
internal sealed interface HeldChanges {
    data class Ready(val changes: List<RootChange>) : HeldChanges
    data object Denied : HeldChanges
    data class Failed(val reason: Failure) : HeldChanges
}

/** A read's status as a refusal, or nothing for one that was answered. */
internal fun heldRefusal(status: Int): HeldChanges? = when (status) {
    in 200..299 -> null
    in 300..399, 401 -> HeldChanges.Failed(Failure.NOT_ADMITTED)
    403, 404 -> HeldChanges.Denied
    else -> HeldChanges.Failed(Failure.REJECTED)
}

/**
 * The owner's side of an org change on the home node, whatever is changed. A guest and an org this node does not hold the root key of are refused before the network. The write token is read
 * first, as for every write of the account.
 */
internal class OrgChangeDesk(viewer: Me, private val get: (String) -> NodeResponse, channel: WriteChannel) {
    private val roots = if (viewer.isGuest) emptySet() else viewer.orgs.filter { it.isRoot == true }.map { it.id }.toSet()
    private val write = AccountWrite(channel)

    fun isRoot(org: String): Boolean = org in roots

    /** The held changes of the whole account, only while the node still says it holds this org's root and the viewer is no guest. */
    fun held(org: String): HeldChanges {
        val me = get("/api/me")
        heldRefusal(me.status)?.let { return it }
        val element = decode<JsonObject>(me.body)
        if ("guest" in element) return HeldChanges.Denied
        val orgs = element["orgs"] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
        val isRoot = orgs.any { (it as? JsonObject)?.let { one -> (one["id"] as? JsonPrimitive)?.content == org && (one["isRoot"] as? JsonPrimitive)?.booleanOrNull == true } == true }
        if (!isRoot) return HeldChanges.Denied
        return HeldChanges.Ready(element["rootChanges"]?.let { decode<List<RootChange>>(it.toString()) }.orEmpty())
    }

    /** Sends a change of [org]; a 200 is the version signed only if [isAsked] says it is of what was asked. */
    fun send(org: String, path: String, body: String, isBusyRefused: Boolean = false, isAsked: (JsonObject) -> Boolean): OrgChangeWrite {
        if (!isRoot(org)) return OrgChangeWrite.Refused(403, "")
        val response = write.send(HttpMethod.POST, path, body)
        return when (response.status) {
            in 300..399, 401 -> OrgChangeWrite.Failed(Failure.NOT_ADMITTED)
            202 -> heldAnswer(response.body)
            in 200..299 -> changedAnswer(response.body, isAsked)
            429 -> OrgChangeWrite.Refused(429, "")
            503 -> if (isBusyRefused) OrgChangeWrite.Refused(503, "") else OrgChangeWrite.NotKnown
            in 400..499 -> OrgChangeWrite.Refused(response.status, refusalReason(response.body))
            else -> OrgChangeWrite.NotKnown
        }
    }

    /** A 202 names the held change by its handle, and is never read as a change that was made. */
    private fun heldAnswer(body: String): OrgChangeWrite = try {
        val raw = decode<JsonObject>(body)
        val handle = (raw["pending"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        if (handle != null && handle.matches(HANDLE_FORM) && "version" !in raw) OrgChangeWrite.Held(handle) else OrgChangeWrite.NotKnown
    } catch (_: NodeFailure) { OrgChangeWrite.NotKnown }

    private fun changedAnswer(body: String, isAsked: (JsonObject) -> Boolean): OrgChangeWrite = try {
        val raw = decode<JsonObject>(body)
        val version = (raw["version"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull
        if (isAsked(raw) && version != null && version >= 0) OrgChangeWrite.Changed(version) else OrgChangeWrite.NotKnown
    } catch (_: NodeFailure) { OrgChangeWrite.NotKnown }
}

/** Whether an answer's field [key] is the string [value]. */
internal fun JsonObject.says(key: String, value: String): Boolean = (this[key] as? JsonPrimitive)?.content == value
