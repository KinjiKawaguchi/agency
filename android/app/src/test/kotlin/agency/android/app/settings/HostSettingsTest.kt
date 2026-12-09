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
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, null)
        assertEquals(listOf(SettingsGroup.CONNECTIONS, SettingsGroup.INPUT), sections.map { it.group })
        assertEquals(listOf("node"), sections[0].rows.map { it.id })
        assertEquals(listOf("voice"), sections[1].rows.map { it.id })
    }

    @Test fun theOwnersPeopleAreInTheOrgGroupBetweenTheNodeAndTheVoiceRows() {
        val whole = agency.android.client.reading.Reading.Complete(listOf(
            agency.android.client.organization.members.OrgPeople("acme", emptyList(), emptyList(), emptyList())))
        val members = agency.android.settings.members.MembersState(whole, emptyMap()) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, members)
        assertEquals(listOf(SettingsGroup.CONNECTIONS, SettingsGroup.ORG, SettingsGroup.INPUT), sections.map { it.group })
        assertEquals(listOf("members"), sections[1].rows.map { it.id })
    }

    @Test fun aGuestHasNoNodeRowAndItsGroupHasNoRow() {
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = null), words, voice, null)
        assertEquals(emptyList<String>(), sections[0].rows.map { it.id })
        assertEquals(listOf("voice"), sections[1].rows.map { it.id })
    }
}
