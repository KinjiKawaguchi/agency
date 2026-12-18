package agency.android.client.held

import agency.android.client.node.*
import kotlinx.serialization.json.*

/** The approval and the terms are a few hundred bytes of text each; more is not one. */
internal const val MOST_APPROVAL_BYTES = 16 * 1024
internal const val MOST_TERMS_BYTES = 64 * 1024

/** A held change's handle: 32 random bytes as unpadded base64url, or less. Not an id of the other kinds (it has capitals). */
private val HANDLE_FORM = Regex("[A-Za-z0-9_-]{1,64}")

internal class HeldApprovalClient(private val get: (String) -> NodeResponse, channel: WriteChannel) : HeldApprovals {
    private val write = AccountWrite(channel)

    override fun terms(org: String, handle: String): HeldTermsResult = try {
        val response = get(path(org, handle, "approval"))
        when {
            response.status in 300..399 || response.status == 401 -> HeldTermsResult.Failed(Failure.NOT_ADMITTED)
            response.status in 200..299 -> readTerms(response.body)
            response.status in 400..499 -> HeldTermsResult.Refused(response.status, refusalReason(response.body))
            else -> HeldTermsResult.Failed(Failure.REJECTED)
        }
    } catch (failure: NodeFailure) { HeldTermsResult.Failed(failure.reason) }

    private fun readTerms(body: String): HeldTermsResult {
        requireNode(body.toByteArray(Charsets.UTF_8).size <= MOST_TERMS_BYTES)
        requireNode(runCatching { Json.parseToJsonElement(body) }.getOrNull() is JsonObject)
        return HeldTermsResult.Read(body)
    }

    override fun approve(org: String, handle: String, signedApproval: String): HeldApprovalResult = try {
        requireNode(signedApproval.toByteArray(Charsets.UTF_8).size <= MOST_APPROVAL_BYTES, Failure.INVALID_INPUT)
        requireNode(runCatching { Json.parseToJsonElement(signedApproval) }.getOrNull() is JsonObject, Failure.INVALID_INPUT)
        val response = write.send(HttpMethod.POST, path(org, handle, "approve"), signedApproval)
        when (response.status) {
            // A 401 here is the node's refusal of an approval that does not hold, never a sign-in that ended: that is the session read before the send.
            in 300..399 -> HeldApprovalResult.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> signedVersion(response.body)
            429 -> HeldApprovalResult.Refused(429, "")
            in 400..499 -> HeldApprovalResult.Refused(response.status, refusalReason(response.body))
            else -> HeldApprovalResult.NotKnown
        }
    } catch (failure: NodeFailure) { HeldApprovalResult.Failed(failure.reason) }

    /** The answer names the version the change was signed in: a whole number above zero, and nothing else is read. */
    private fun signedVersion(body: String): HeldApprovalResult {
        val version = try {
            ((decode<JsonObject>(body)["version"] as? JsonPrimitive)?.takeIf { !it.isString })?.longOrNull
        } catch (_: NodeFailure) { null }
        return if (version != null && version > 0) HeldApprovalResult.Signed(version) else HeldApprovalResult.NotKnown
    }

    private fun path(org: String, handle: String, last: String): String {
        requireNode(handle.matches(HANDLE_FORM), Failure.INVALID_INPUT)
        return "/api/orgs/${pathId(org)}/root-changes/$handle/$last"
    }
}
