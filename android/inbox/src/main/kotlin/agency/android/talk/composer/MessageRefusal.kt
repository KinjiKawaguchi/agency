package agency.android.talk.composer

import agency.android.talk.TalkWords

/**
 * What the team's node refused a message for, from the words the home node repeats (crates/agency-core/src/conversations/refusal.rs,
 * `in_own_words`), as the web's `refusalOf` reads them: a closed list, so a refusal has a kind, and anything not on it is the team
 * node's own, with no reason given. The node's words are never shown.
 */
internal sealed interface MessageRefusal {
    /** A refusal with a sentence of its own; `key` is its word in the catalog (`refusal.lines.<key>`). */
    enum class Kind(val key: String) : MessageRefusal {
        CUSTODY("custody"), EXPIRED("expired"), TAKES_NONE("takesNone"), OWNER_ONLY("ownerOnly"), NO_AGENT("noAgent"),
        RUNTIME("runtime"), NODE("node"),
    }
    /** A reason a runtime gave that has no sentence of its own, said after the runtime's (`refusal.reasons.<key>`). */
    enum class RuntimeReason(val key: String) : MessageRefusal { SIGNATURE("signature"), DEVICE("device"), DEFINITION("definition"), MALFORMED("malformed") }
}

private val WHOLE: Map<String, MessageRefusal> = mapOf(
    "the message expired, or its time is too far ahead" to MessageRefusal.Kind.EXPIRED,
    "this team takes no messages now" to MessageRefusal.Kind.TAKES_NONE,
    "this device cannot write to agents: its key is not kept as this team takes" to MessageRefusal.Kind.CUSTODY,
    "only the owner of this team writes to its agents" to MessageRefusal.Kind.OWNER_ONLY,
    "no agent of this team takes messages at that target" to MessageRefusal.Kind.NO_AGENT,
    "the team's runtime refused the message" to MessageRefusal.Kind.RUNTIME,
)

private const val RUNTIME_PREFIX = "the team's runtime refused the message: "

private val RUNTIME_REASONS: Map<String, MessageRefusal> = mapOf(
    "custody" to MessageRefusal.Kind.CUSTODY, "owner" to MessageRefusal.Kind.OWNER_ONLY, "expired" to MessageRefusal.Kind.EXPIRED,
    "signature" to MessageRefusal.RuntimeReason.SIGNATURE, "device" to MessageRefusal.RuntimeReason.DEVICE,
    "definition" to MessageRefusal.RuntimeReason.DEFINITION, "malformed" to MessageRefusal.RuntimeReason.MALFORMED,
)

/** The refusal a message was held for; `said` is what the node repeated, if it said anything. */
internal fun refusalOf(said: String?): MessageRefusal {
    if (said == null) return MessageRefusal.Kind.NODE
    WHOLE[said]?.let { return it }
    if (said.startsWith(RUNTIME_PREFIX)) return RUNTIME_REASONS[said.removePrefix(RUNTIME_PREFIX)] ?: MessageRefusal.Kind.NODE
    return MessageRefusal.Kind.NODE
}

/** The line under a message that did not arrive: the lead, then the one sentence of its cause. */
internal fun refusalLine(refusal: MessageRefusal, words: TalkWords): String = words.text("refusal.lead") + when (refusal) {
    is MessageRefusal.Kind -> words.text("refusal.lines.${refusal.key}")
    is MessageRefusal.RuntimeReason -> words.text("refusal.runtimeBecause", "reason" to words.text("refusal.reasons.${refusal.key}"))
}
