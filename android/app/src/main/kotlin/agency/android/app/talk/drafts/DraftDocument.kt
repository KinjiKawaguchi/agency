package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.node.NodeAddress
import agency.android.client.talk.ConversationKey
import java.util.Base64
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

internal const val MAX_DRAFT_BYTES = 1024 * 1024
internal val draftJson = Json { encodeDefaults = true }

@Serializable
internal data class DraftDocument(val home: String, val generation: String,
    val records: List<DraftRecord>, val version: Int) {
    fun checked(expectedHome: String): DraftDocument {
        require(home == expectedHome && home == NodeAddress.parse(home).origin && version == 1)
        require(uuid(generation))
        require(records.map { it.scope(home) }.distinct().size == records.size)
        records.forEach { require(uuid(it.revision)); it.text() }
        return this
    }
}

@Serializable
internal data class DraftRecord(val account: String, val org: String, val team: String,
    val agent: String, val revision: String, val encodedText: String) {
    fun scope(home: String) = DraftScope(KeyScope(home, account), ConversationKey(org, team, agent))
    fun matches(scope: DraftScope): Boolean = account == scope.owner.account &&
        org == scope.conversation.org && team == scope.conversation.team && agent == scope.conversation.talkWith

    /** Encoding UTF-16 code units preserves even an unfinished surrogate while the author edits. Not encryption. */
    fun text(): String {
        val bytes = Base64.getDecoder().decode(encodedText)
        require(bytes.size % 2 == 0)
        return CharArray(bytes.size / 2) { index ->
            (((bytes[index * 2].toInt() and 255) shl 8) or (bytes[index * 2 + 1].toInt() and 255)).toChar()
        }.concatToString()
    }

    companion object {
        fun from(scope: DraftScope, text: String): DraftRecord {
            require(text.length <= MAX_DRAFT_BYTES / 2)
            val bytes = ByteArray(text.length * 2) { index ->
                val char = text[index / 2].code
                (if (index % 2 == 0) char ushr 8 else char and 255).toByte()
            }
            return DraftRecord(scope.owner.account, scope.conversation.org, scope.conversation.team,
                scope.conversation.talkWith, UUID.randomUUID().toString(), Base64.getEncoder().encodeToString(bytes))
        }
    }
}

private fun uuid(value: String): Boolean = try { UUID.fromString(value).toString() == value } catch (_: Exception) { false }
