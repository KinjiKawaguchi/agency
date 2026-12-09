package agency.android.app.settings

import agency.android.app.desk.HostState
import agency.android.app.admission.NodeFactsHomeNode
import agency.android.client.reading.Reading
import agency.android.settings.*
import org.junit.Assert.assertEquals
import org.junit.Test

class HostSettingsTest {
    private val words = SettingsWords.forLanguage("en")
    private val voice = SettingsRow("voice", "Voice input", null, Reading.Complete("On")) {}
    private val facts = NodeFactsHomeNode { "0.8.0" }

    @Test fun aMemberOfANodeThatSaysItsVersionHasTheNodeRowBeforeTheVoiceRow() {
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice)
        assertEquals(listOf(SettingsGroup.CONNECTIONS, SettingsGroup.INPUT), sections.map { it.group })
        assertEquals(listOf("node"), sections[0].rows.map { it.id })
        assertEquals(listOf("voice"), sections[1].rows.map { it.id })
    }

    @Test fun aGuestHasNoNodeRowAndItsGroupHasNoRow() {
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = null), words, voice)
        assertEquals(emptyList<String>(), sections[0].rows.map { it.id })
        assertEquals(listOf("voice"), sections[1].rows.map { it.id })
    }
}
