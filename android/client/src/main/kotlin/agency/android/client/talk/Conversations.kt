package agency.android.client.talk

/** Account-bound operations. Metadata is a read snapshot; operations must check current admission. */
interface Conversations {
    val account: String
    val isGuest: Boolean
    val available: Boolean
    val canSearch: Boolean
    val canMarkRead: Boolean
    fun list(): ConversationList
    fun search(query: String): ConversationList
    fun conversation(key: ConversationKey): Conversation
    fun markRead(key: ConversationKey, through: String): ReadMarked
    fun send(submission: SignedMessageSubmission): MessageSendResult
}
