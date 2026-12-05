package agency.android.inbox

import kotlinx.serialization.json.Json

class InboxWords private constructor(private val words: Map<String, String>) {
    fun text(key: String, vararg values: Pair<String, Any>): String {
        val replacements = values.toMap()
        return Regex("\\{([a-z]+)\\}").replace(words.getValue(key)) { match ->
            replacements[match.groupValues[1]]?.toString() ?: match.value
        }
    }

    fun count(key: String, count: Int): String = text("$key.${if (count == 1) "one" else "many"}", "count" to count)

    fun matching(count: Int): String = text("applied.matching.${if (count == 1) "one" else "many"}", "shown" to count)

    companion object {
        fun forLanguage(language: String): InboxWords {
            val source = if (language == "ja") EmbeddedInboxWords.ja else EmbeddedInboxWords.en
            return InboxWords(Json.decodeFromString<Map<String, String>>(source))
        }
    }
}
