package agency.android.talk.composer

import agency.android.client.node.NodeFailure
import agency.android.client.talk.ConversationKey
import agency.android.client.talk.checkedMessageText
import java.util.UUID

data class MessageScope(val home: String, val account: String, val conversation: ConversationKey)
enum class MessageReadiness { READING, READY, NOT_ADDED, UNAVAILABLE, SIGN_IN, KEPT_UNREADABLE }
enum class MessageDraftProblem { EMPTY, TOO_LONG, HIDDEN }
enum class MessageProblem { SIGNING, KEEPING, SIGN_IN }
enum class MessageCompletion { KEPT, CANCELLED, SIGNING_FAILED, KEEPING_FAILED, SIGN_IN }

data class MessageDraft(val text: String, val characters: Int, val problem: MessageDraftProblem?) {
    val showCount: Boolean get() = characters >= 3600
}

/** The web composer trims ECMAScript whitespace; the signed-text boundary does not trim. */
fun messageDraft(raw: String): MessageDraft {
    val text = raw.trim { char -> when (char.code) {
        in 0x0009..0x000D, 0x0020, 0x00A0, 0x1680, in 0x2000..0x200A,
        0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF -> true
        else -> false
    } }
    val count = text.codePointCount(0, text.length)
    val problem = when {
        text.isEmpty() -> MessageDraftProblem.EMPTY
        count > 4000 -> MessageDraftProblem.TOO_LONG
        else -> try { checkedMessageText(text); null } catch (_: NodeFailure) { MessageDraftProblem.HIDDEN }
    }
    return MessageDraft(text, count, problem)
}

/** A frozen instruction to the host, not a signed message or permission to send without authentication. */
data class MessageSubmission(val session: String, val scope: MessageScope, val sequence: Long,
    val revision: Long, val label: String, val text: String) {
    override fun toString(): String = "MessageSubmission"
}

data class MessageComposition(val scope: MessageScope, val label: String,
    val readiness: MessageReadiness = MessageReadiness.READING, val draft: String = "",
    val session: String = UUID.randomUUID().toString(), val revision: Long = 0, val sequence: Long = 0,
    val submission: MessageSubmission? = null, val problem: MessageProblem? = null,
) {
    val validated: MessageDraft get() = messageDraft(draft)
    val canSubmit: Boolean get() = readiness == MessageReadiness.READY && submission == null && validated.problem == null

    fun edit(text: String): MessageComposition = if (draft == text) this
        else copy(draft = text, revision = revision + 1, problem = null)

    fun begin(): MessageCompositionStep {
        if (!canSubmit) return MessageCompositionStep(this)
        val attempt = MessageSubmission(session, scope, sequence + 1, revision, label, validated.text)
        return MessageCompositionStep(copy(submission = attempt, sequence = attempt.sequence, problem = null), attempt)
    }

    /** KEPT means the host has retained the signed message durably, never that the agent received it. */
    fun complete(attempt: MessageSubmission, result: MessageCompletion): MessageComposition {
        if (attempt.session != session || attempt.scope != scope || submission != attempt) return this
        val cleared = result == MessageCompletion.KEPT && revision == attempt.revision
        return copy(submission = null, draft = if (cleared) "" else draft,
            revision = revision + if (cleared) 1 else 0,
            readiness = if (result == MessageCompletion.SIGN_IN) MessageReadiness.SIGN_IN else readiness,
            problem = when (result) {
                MessageCompletion.KEPT, MessageCompletion.CANCELLED -> null
                MessageCompletion.SIGNING_FAILED -> MessageProblem.SIGNING
                MessageCompletion.KEEPING_FAILED -> MessageProblem.KEEPING
                MessageCompletion.SIGN_IN -> MessageProblem.SIGN_IN
            })
    }
}

data class MessageCompositionStep(val state: MessageComposition, val submission: MessageSubmission? = null)
