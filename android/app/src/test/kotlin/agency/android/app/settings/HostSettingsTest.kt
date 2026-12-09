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

    private fun rows(sections: List<SettingsSection>, group: SettingsGroup) = sections.single { it.group == group }.rows.map { it.id }

    @Test fun aMemberOfANodeThatSaysItsVersionHasTheNodeRowBeforeTheVoiceRow() {
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, null, null)
        assertEquals(listOf(SettingsGroup.CONNECTIONS, SettingsGroup.ORG, SettingsGroup.INPUT), sections.map { it.group })
        assertEquals(listOf("node"), rows(sections, SettingsGroup.CONNECTIONS))
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.ORG))
        assertEquals(listOf("voice"), rows(sections, SettingsGroup.INPUT))
    }

    @Test fun theOwnersPeopleAreInTheOrgGroupBetweenTheNodeAndTheVoiceRows() {
        val whole = agency.android.client.reading.Reading.Complete(listOf(
            agency.android.client.organization.members.OrgPeople("acme", emptyList(), emptyList(), emptyList())))
        val members = agency.android.settings.members.MembersState(whole, emptyMap()) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, members, null)
        assertEquals(listOf(SettingsGroup.CONNECTIONS, SettingsGroup.ORG, SettingsGroup.INPUT), sections.map { it.group })
        assertEquals(listOf("members"), rows(sections, SettingsGroup.ORG))
    }

    @Test fun theOwnersHistoryFollowsThePeopleInTheOrgGroup() {
        val page = agency.android.client.organization.history.HistoryPage("acme", emptyList(), false)
        val source = agency.android.client.organization.history.OrgHistorySource { org, _ -> agency.android.client.organization.history.HistoryRead.Ready(page) }
        val history = agency.android.settings.history.HistoryState(agency.android.client.reading.Reading.Complete(listOf(page)), emptyMap(), source) {}
        val people = agency.android.settings.members.MembersState(agency.android.client.reading.Reading.Complete(listOf(
            agency.android.client.organization.members.OrgPeople("acme", emptyList(), emptyList(), emptyList()))), emptyMap()) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, people, history)
        assertEquals(listOf("members", "history"), rows(sections, SettingsGroup.ORG))
    }

    @Test fun aGuestHasNoNodeRowAndNoPeopleRowAndItsGroupsHaveNoRow() {
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = null), words, voice, null, null)
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.CONNECTIONS))
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.ORG))
        assertEquals(listOf("voice"), rows(sections, SettingsGroup.INPUT))
    }
}
