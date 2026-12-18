package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import agency.android.client.inbox.*
import agency.android.client.inbox.places.Place
import agency.android.client.node.SignedDecisionSubmission
import agency.android.inbox.decision.*
import agency.android.inbox.item.*
import java.time.Duration
import java.time.Instant
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*
import uniffi.agency_client_protocol.prepareEnvelope

internal const val MAX_KEPT_DECISION_BYTES = 256 * 1024
internal val keptJson = Json { encodeDefaults = true }

/** Disk records belong to the host, not to the reusable screen or its coroutine session. */
@Serializable
internal data class KeptDecision(
    val home: String, val account: String, val commandId: String,
    val publicKey: String, val document: String, val view: KeptRequest,
    val choice: String?, val text: String, val draftChoice: String?, val draftText: String,
    val title: String?, val choiceLabel: String?, val phase: KeptPhase = KeptPhase.QUEUED,
    val status: Int? = null, val reason: String? = null,
    /** The place of the request's page the draft's comment was about, whose line is in [text]: kept so that the draft read back gives the same text. */
    val draftPlace: KeptPlace? = null,
) {
    val scope: KeyScope get() = KeyScope(home, account)
    override fun toString(): String = "KeptDecision"

    /** Verify the exact retained document before it can be restored or submitted. */
    fun checked(expected: KeyScope, session: String, now: Instant): CheckedDecision = outboxGuard {
        require(scope == expected && UUID.fromString(commandId).toString() == commandId)
        require(publicKey.startsWith("p256:"))
        require(document.length <= 64 * 1024 && status.let { it == null || it in 100..599 })
        require(reason == null || reason.length <= 4096)
        val signed = keptJson.parseToJsonElement(document).jsonObject
        val body = signed.getValue("body").jsonObject
        val signer = signed.string("signer")
        prepareEnvelope(body.toString(), signer, publicKey).use { prepared ->
            require(prepared.completed(signed.string("signature")) == document)
        }
        require(body.string("account") == account && body.string("org") == view.org && body.string("team") == view.team)
        require(body.string("kind") == view.request.answerWith.kind && body.string("target") == view.request.answerWith.target)
        require(body.string("id") == commandId.replace("-", ""))
        val payload = body.getValue("payload").jsonObject
        require(payload.string("text") == text && payload["choice"]?.jsonPrimitive?.content == choice)
        val item = view.item(account)
        val response = ItemResponse(item.key, item.request.answerWith, choice, text)
        val draft = ItemDraft(item.key, draftChoice, draftText, draftPlace?.let { Place(it.id, it.heading) })
        require(response == item.response(draft) || response == item.response(draft, commentOnly = true))
        val command = DecisionCommand(DecisionScope(home, account), session, commandId, response, DecisionNotes(title, choiceLabel))
        val at = Instant.parse(body.string("at"))
        require(Duration.between(now, at).seconds <= 300)
        CheckedDecision(this, RecentDecision(command, item, draft, result(at, now), signedAt = at, createdAt = at.toString()),
            signer, at, SignedDecisionSubmission(document, title, choiceLabel))
    }

    fun expired(now: Instant): Boolean = outboxGuard {
        val at = Instant.parse(keptJson.parseToJsonElement(document).jsonObject.getValue("body").jsonObject.string("at"))
        phase == KeptPhase.EXPIRED || Duration.between(at, now).seconds > 7L * 24 * 60 * 60
    }

    fun completed(result: DecisionResult): KeptDecision = when (result) {
        is DecisionResult.Retryable -> copy(phase = if (result.kind == RetryKind.SIGN_IN) KeptPhase.SIGN_IN else KeptPhase.QUEUED,
            status = result.reason?.status, reason = result.reason?.text)
        is DecisionResult.Refused -> copy(phase = KeptPhase.REFUSED, status = result.reason.status, reason = result.reason.text)
        is DecisionResult.Unexpected -> copy(phase = KeptPhase.UNEXPECTED, status = result.status, reason = null)
        DecisionResult.Expired -> copy(phase = KeptPhase.EXPIRED, status = null, reason = null)
        DecisionResult.Accepted -> throw OutboxUnavailable()
    }

    private fun result(at: Instant, now: Instant): DecisionResult = when {
        phase == KeptPhase.EXPIRED -> DecisionResult.Expired
        phase == KeptPhase.REFUSED -> DecisionResult.Refused(DecisionReason.fromNode(reason, status))
        phase == KeptPhase.UNEXPECTED -> DecisionResult.Unexpected(status)
        Duration.between(at, now).seconds > 7L * 24 * 60 * 60 -> DecisionResult.Expired
        else -> DecisionResult.Retryable(at, DecisionReason.fromNode(reason, status),
            if (phase == KeptPhase.SIGN_IN) RetryKind.SIGN_IN else RetryKind.SEND_AGAIN)
    }

    companion object {
        fun signed(entry: RecentDecision, document: String, publicKey: String): KeptDecision {
            val command = entry.command
            return KeptDecision(command.scope.node, command.scope.account, command.id, publicKey, document,
                KeptRequest.from(entry.item), entry.response.choice, entry.response.text,
                entry.draft.choice, entry.draft.text, command.notes.title, command.notes.choiceLabel,
                draftPlace = entry.draft.place?.let { KeptPlace(it.id, it.heading) })
        }
    }
}

/** A place of a request's page as a kept draft names it. */
@Serializable internal data class KeptPlace(val id: String, val heading: String)

@Serializable internal enum class KeptPhase { QUEUED, SIGN_IN, REFUSED, UNEXPECTED, EXPIRED }

/** Retains the reader's original context even after the node stops listing the request. */
@Serializable
internal data class KeptRequest(
    val org: String, val team: String, val request: Request, val orgLabel: String, val teamLabel: String,
    val people: List<Person>, val viewer: String?, val isMine: Boolean, val source: SnapshotSource,
) {
    fun item(account: String): RequestItem = RequestItem(RequestKey(org, team, request.id), request,
        orgLabel, teamLabel, people, viewer, account, isMine, source)

    companion object {
        fun from(item: RequestItem) = KeptRequest(item.key.org, item.key.team, item.request, item.orgLabel,
            item.teamLabel, item.people, item.viewer, item.isMine, item.source)
    }
}

internal class CheckedDecision(val kept: KeptDecision, val recent: RecentDecision,
    val signer: String, val signedAt: Instant, val submission: SignedDecisionSubmission)

private fun JsonObject.string(name: String): String = getValue(name).jsonPrimitive.let {
    require(it.isString)
    it.content
}

internal open class OutboxUnavailable : Exception("Kept decisions are not available.")
internal class DecisionNotKept : OutboxUnavailable()
internal inline fun <T> outboxGuard(block: () -> T): T = try { block() }
catch (_: Exception) { throw OutboxUnavailable() }
catch (_: LinkageError) { throw OutboxUnavailable() }
