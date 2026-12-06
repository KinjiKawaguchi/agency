package agency.android.organization

import agency.android.inbox.EmbeddedInboxWords
import kotlinx.serialization.json.Json

internal class OrganizationWords private constructor(private val words: Map<String, String>) {
    fun text(key: String, vararg values: Pair<String, Any>): String {
        val replacements = values.toMap()
        return Regex("\\{([a-z]+)\\}").replace(words.getValue(key)) { match ->
            replacements[match.groupValues[1]]?.toString() ?: match.value
        }
    }
    companion object {
        fun forLanguage(language: String) = OrganizationWords(Json.decodeFromString<Map<String, String>>(
            if (language == "ja") EmbeddedInboxWords.org_ja else EmbeddedInboxWords.org_en))
    }
}
