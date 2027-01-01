package agency.android.settings.history

import agency.android.inbox.EmbeddedInboxWords
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** An entry of an org's history is a change with a number on every screen, as on the web: no screen calls it a version (docs/glossary.md, "History"). */
class ChangeWordsTest {
    private val files = listOf(EmbeddedInboxWords.org_en, EmbeddedInboxWords.org_ja, EmbeddedInboxWords.settings_en, EmbeddedInboxWords.settings_ja)

    @Test fun theNodesListAndTheHistoryNeverSayVersion() {
        val said = files.flatMap { Json.decodeFromString<Map<String, String>>(it).entries }
            .filter { it.key.startsWith("convergence.") || it.key.startsWith("history.") || it.key == "about.history" }
        assertTrue("both screens in both languages: ${said.size}", said.size > 60)
        assertEquals(emptyList<String>(), said.filter { Regex("version|版", RegexOption.IGNORE_CASE).containsMatchIn(it.value.replace(Regex("\\{[a-zA-Z]+\\}"), "")) }.map { it.key })
    }
}
