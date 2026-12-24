package agency.android.client.organization.claims

import agency.android.client.inbox.Me
import agency.android.client.node.*
import agency.android.client.text.hasHidden
import kotlinx.serialization.json.*

internal const val MOST_CLAIMS = 200
private const val MOST_TEXT = 200
private const val MOST_LINK = 2048
private const val MOST_EMAIL = 320

/**
 * The claim routes for the owner. A guest is not asked. A list the node answers 403 or 404 for is none to show. A write is sent with the account's write token; its refusal keeps the node's
 * status and code, and a write whose answer did not come or did not read is [ClaimWrite.NotKnown], never done and never refused.
 */
internal class SeatClaimsClient(viewer: Me, private val get: (String) -> NodeResponse, channel: WriteChannel) : SeatClaims {
    private val allowed = !viewer.isGuest
    private val write = AccountWrite(channel)

    override fun waiting(): ClaimsRead = try {
        if (!allowed) ClaimsRead.None else {
            val response = get("/api/claims")
            when (response.status) {
                403, 404 -> ClaimsRead.None
                in 300..399, 401 -> ClaimsRead.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> ClaimsRead.Ready(readClaims(response.body))
                else -> ClaimsRead.Failed(Failure.REJECTED)
            }
        }
    } catch (failure: NodeFailure) { ClaimsRead.Failed(failure.reason) }

    override fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink> = send(
        { claimLinkPath(org, seat) },
        {
            requireNode(email.length <= MOST_EMAIL, Failure.INVALID_INPUT)
            buildJsonObject { put("email", email) }
        },
    ) { response -> readLink(response.body) }

    override fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation> =
        send({ claimConfirmPath(claim) }, { buildJsonObject { put("pairingCode", pairingCode) } }) { response ->
            if (response.status == 202) Confirmation.HELD else Confirmation.SIGNED
        }

    override fun reject(claim: String): ClaimWrite<Unit> = send({ claimRejectPath(claim) }, { buildJsonObject {} }) {}

    private fun <T> send(path: () -> String, body: () -> JsonObject, done: (NodeResponse) -> T): ClaimWrite<T> = try {
        if (!allowed) ClaimWrite.Refused(403, null) else {
            val response = write.send(HttpMethod.POST, path(), body().toString())
            when (response.status) {
                in 300..399, 401 -> ClaimWrite.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> try { ClaimWrite.Done(done(response)) } catch (_: NodeFailure) { ClaimWrite.NotKnown }
                429 -> ClaimWrite.Refused(429, null)
                in 400..499 -> ClaimWrite.Refused(response.status, refusalCode(response.body))
                else -> ClaimWrite.NotKnown
            }
        }
    } catch (failure: NodeFailure) { ClaimWrite.Failed(failure.reason) }
}

private fun refusalCode(body: String): String? = try {
    (decode<JsonObject>(body)["code"] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { it.length <= MOST_TEXT }
} catch (_: NodeFailure) { null }

/** A link is copied as it is, so one with a hidden character or past its bound is refused whole, never cut or cleaned. */
private fun readLink(body: String): ClaimLink {
    val raw = decode<JsonObject>(body)
    val link = raw.text("link")
    requireNode(link.startsWith("http") && link.length <= MOST_LINK && !hasHidden(link))
    return ClaimLink(link, raw.boolean("localOnly"))
}

private fun readClaims(body: String): List<WaitingClaim> {
    val claims = decode<JsonObject>(body).list("claims", MOST_CLAIMS).map(::claim)
    requireNode(claims.map { it.id }.distinct().size == claims.size)
    return claims
}

/** The id is the org's and the seat's, which the confirm is sent to; the pairing code is compared by eye and sent back, so it is read as it is or not at all. */
private fun claim(element: JsonElement): WaitingClaim {
    val raw = element.obj()
    val (org, seat) = raw.id("org") to raw.id("seat")
    val id = raw.text("id")
    requireNode(id == "$org.$seat")
    val code = raw.text("pairingCode")
    requireNode(code.isNotEmpty() && code.length <= MOST_TEXT && !hasHidden(code))
    return WaitingClaim(id, org, seat, raw.label("seatLabel", MOST_TEXT), raw.label("deviceLabel", MOST_TEXT), code, raw.time("redeemedAt"), prompt(raw))
}

/** A word this app does not know is read as no prompt: the claim is then shown as the node's list of held changes says. */
private fun prompt(raw: JsonObject): ScreenPrompt? = if ("screenPrompt" !in raw) null else when (raw.text("screenPrompt")) {
    "up" -> ScreenPrompt.UP
    "ready" -> ScreenPrompt.READY
    else -> null
}
