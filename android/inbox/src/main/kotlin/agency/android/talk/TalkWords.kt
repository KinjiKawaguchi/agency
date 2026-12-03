package agency.android.talk

import agency.android.inbox.EmbeddedInboxWords
import kotlinx.serialization.json.Json

class TalkWords private constructor(private val words: Map<String, String>) {
    fun text(key: String, vararg values: Pair<String, Any>): String {
        val replacements = values.toMap()
        return Regex("\\{([a-z]+)\\}").replace(words.getValue(key)) { match ->
            replacements[match.groupValues[1]]?.toString() ?: match.value
        }
    }

    fun count(key: String, count: Long): String =
        text("$key.${if (count == 1L) "one" else "many"}", "count" to count)

    companion object {
        fun forLanguage(language: String): TalkWords = TalkWords(Json.decodeFromString(
            if (language == "ja") EmbeddedInboxWords.talk_ja else EmbeddedInboxWords.talk_en,
        ))
    }
}
