package agency.android.client.talk

import agency.android.client.node.*
import agency.android.client.text.trimNodeWhitespace

/** Blocking calls on the host's I/O dispatcher. No credentials, queries or entries are persisted. */
class ConversationClient internal constructor(
    private val capabilities: Set<String>,
    private val owner: Boolean,
    override val account: String,
    private val get: (String) -> NodeResponse,
    private val post: (String, String) -> NodeResponse,
) : Conversations {
    override val isGuest: Boolean get() = !owner
    override val available: Boolean get() = owner && "agentMessages" in capabilities
    override val canSearch: Boolean get() = available && "conversationSearch" in capabilities
    override val canMarkRead: Boolean get() = available && "conversationUnread" in capabilities

    /** The host must retain this verified document before calling, and keep it until Accepted. */
    override fun send(submission: SignedMessageSubmission): MessageSendResult {
        requireAvailable()
        requireNode(submission.account == account, Failure.NOT_ADMITTED)
        return try { messageResult(post(submission.path, submission.body)) }
        catch (failure: NodeFailure) {
            when (failure.reason) {
                Failure.TRANSPORT -> MessageSendResult.Retryable()
                Failure.NOT_ADMITTED -> MessageSendResult.SignInRequired
                else -> MessageSendResult.Unexpected()
            }
        }
    }

    override fun list(): ConversationList {
        requireAvailable()
        return readList(accepted(get("/api/conversations")), search = false)
    }

    override fun search(query: String): ConversationList {
        requireAvailable()
        requireNode(canSearch, Failure.UPDATE_NODE)
        requireNode(validScalars(query, 100) && trimNodeWhitespace(query).isNotEmpty(), Failure.INVALID_INPUT)
        val response = post("/api/conversations/search", wireJson.encodeToString(SearchQuery(query)))
        return readList(accepted(response), search = true)
    }

    override fun conversation(key: ConversationKey): Conversation {
        requireAvailable()
        val conversation = decode<Conversation>(accepted(get(key.path())))
        requireNode(conversation.key == key)
        requireNode(conversation.entries.map { it.id }.distinct().size == conversation.entries.size)
        return conversation.copy(entries = conversation.entries.map(::checkedEntry))
    }

    /** Call only for an entry actually shown, never just because its conversation was fetched. */
    override fun markRead(key: ConversationKey, through: String): ReadMarked {
        requireAvailable()
        requireNode(canMarkRead, Failure.UPDATE_NODE)
        requireNode(validScalars(through, 200) && through.none(Char::isISOControl), Failure.INVALID_INPUT)
        val response = post(key.path() + "/read", wireJson.encodeToString(ReadThrough(through)))
        return decode<ReadMarked>(accepted(response))
            .also { requireNode(it.unread in 0..MAX_UNREAD) }
    }

    private fun requireAvailable() {
        requireNode(owner, Failure.NOT_ADMITTED)
        requireNode(available, Failure.UPDATE_NODE)
    }

    private fun readList(body: String, search: Boolean): ConversationList {
        val answer = decode<ConversationList>(body)
        requireNode(answer.agents.map { it.key }.distinct().size == answer.agents.size)
        return answer.copy(agents = answer.agents.map { agent ->
            requireNode(agent.unread == null || agent.unread in 0..MAX_UNREAD)
            agent.copy(unread = agent.unread.takeIf { canMarkRead }, hit = agent.hit.takeIf { search })
        })
    }
}

/** Retain status for quiet denial, sign-in, not-found and retry states; never retain the node's error text. */
class ConversationHttpFailure(val status: Int) : Exception("Conversation request failed ($status)")

private fun accepted(response: NodeResponse): String {
    if (response.status !in 200..299) throw ConversationHttpFailure(response.status)
    return response.body
}

private const val MAX_UNREAD = 4_294_967_295L

private fun ConversationKey.path(): String {
    requireNode(talkWith.matches(Regex("[A-Za-z0-9][A-Za-z0-9_-]{0,119}")), Failure.INVALID_INPUT)
    return "/api/orgs/${pathId(org)}/teams/${pathId(team)}/conversations/$talkWith"
}

private fun validScalars(value: String, limit: Int): Boolean =
    value.codePointCount(0, value.length) in 1..limit && value.codePoints().noneMatch { it in 0xD800..0xDFFF }

private fun checkedEntry(entry: ConversationEntry): ConversationEntry {
    requireNode(validScalars(entry.id, 200) && entry.id.none(Char::isISOControl))
    when (entry.kind) {
        "message" -> requireNode(entry.text != null && entry.state != null)
        "reply" -> requireNode(entry.text != null && entry.inReplyTo != null)
        "held" -> requireNode(entry.inReplyTo != null)
    }
    return if (entry.kind in setOf("message", "reply")) entry
        else entry.copy(text = null, reason = null, state = null, isWrittenAgain = false)
}
