package agency.android.inbox

import kotlinx.serialization.json.Json

class InboxWords private constructor(private val words: Map<String, String>) {
    fun text(key: String, vararg values: Pair<String, Any>): String {
        val replacements = values.toMap()
        return Regex("\\{([a-zA-Z]+)\\}").replace(words.getValue(key)) { match ->
            replacements[match.groupValues[1]]?.toString() ?: match.value
        }
    }

    fun has(key: String): Boolean = key in words

    /** These words as a held change is worded from them (`root.<kind>`). */
    val held: agency.android.client.held.HeldWords = object : agency.android.client.held.HeldWords {
        override fun has(key: String) = this@InboxWords.has(key)
        override fun text(key: String, vararg values: Pair<String, Any>) = this@InboxWords.text(key, *values)
    }

    fun count(key: String, count: Int): String = text("$key.${if (count == 1) "one" else "many"}", "count" to count)

    companion object {
        fun forLanguage(language: String): InboxWords {
            val source = if (language == "ja") EmbeddedInboxWords.ja else EmbeddedInboxWords.en
            return InboxWords(Json.decodeFromString<Map<String, String>>(source))
        }
    }
}
