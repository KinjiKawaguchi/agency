package agency.android.client.talk

import kotlinx.serialization.Serializable

/** Optional values remain absent until the node supplies them. Lists have no stand-in defaults. */
@Serializable data class ConversationList(
    val agents: List<TalkableAgent>,
    val unavailable: List<UnreadTeam>,
)

@Serializable data class UnreadTeam(val org: String, val team: String)

@Serializable data class TalkableAgent(
    val org: String,
    val team: String,
    val teamLabel: String,
    val talkWith: String,
    val label: String,
    val isAwaitingReply: Boolean,
    val state: String? = null,
    val orgAgent: String? = null,
    val last: LastEntry? = null,
    val unread: Long? = null,
    val hit: SearchHit? = null,
    val takesCustody: List<String>? = null,
) {
    val key: ConversationKey get() = ConversationKey(org, team, talkWith)
}

@Serializable data class LastEntry(val at: String, val kind: String, val text: String? = null)
@Serializable data class SearchHit(val id: String, val at: String, val kind: String, val text: String)
@Serializable data class ReadMarked(val unread: Long)

@Serializable data class Conversation(
    val org: String,
    val team: String,
    val teamLabel: String,
    val talkWith: String,
    val label: String,
    val isAwaitingReply: Boolean,
    val entries: List<ConversationEntry>,
    val state: String? = null,
    val readAt: String? = null,
) {
    val key: ConversationKey get() = ConversationKey(org, team, talkWith)
}

/** Unknown kinds have no displayable text; held replies never expose a supplied text field. */
@Serializable data class ConversationEntry(
    val id: String,
    val at: String,
    val kind: String,
    val text: String? = null,
    val state: String? = null,
    val reason: String? = null,
    val inReplyTo: List<String>? = null,
    val isWrittenAgain: Boolean = false,
)

data class ConversationKey(val org: String, val team: String, val talkWith: String)

@Serializable internal data class SearchQuery(val q: String)
@Serializable internal data class ReadThrough(val through: String)
