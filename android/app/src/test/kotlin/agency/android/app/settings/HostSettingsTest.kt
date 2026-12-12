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
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads())
        assertEquals(listOf(SettingsGroup.SECURITY, SettingsGroup.CONNECTIONS, SettingsGroup.ORG, SettingsGroup.NOTICES, SettingsGroup.INPUT), sections.map { it.group })
        assertEquals(listOf("node"), rows(sections, SettingsGroup.CONNECTIONS))
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.ORG))
        assertEquals(listOf("voice"), rows(sections, SettingsGroup.INPUT))
    }

    @Test fun theOwnersPeopleAreInTheOrgGroupBetweenTheNodeAndTheVoiceRows() {
        val whole = agency.android.client.reading.Reading.Complete(listOf(
            agency.android.client.organization.members.OrgPeople("acme", emptyList(), emptyList(), emptyList())))
        val members = agency.android.settings.members.MembersState(whole, emptyMap()) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads(members = members))
        assertEquals(listOf(SettingsGroup.SECURITY, SettingsGroup.CONNECTIONS, SettingsGroup.ORG, SettingsGroup.NOTICES, SettingsGroup.INPUT), sections.map { it.group })
        assertEquals(listOf("members"), rows(sections, SettingsGroup.ORG))
    }

    @Test fun theOwnersHistoryFollowsThePeopleInTheOrgGroup() {
        val page = agency.android.client.organization.history.HistoryPage("acme", emptyList(), false)
        val source = agency.android.client.organization.history.OrgHistorySource { org, _ -> agency.android.client.organization.history.HistoryRead.Ready(page) }
        val history = agency.android.settings.history.HistoryState(agency.android.client.reading.Reading.Complete(listOf(page)), emptyMap(), source) {}
        val people = agency.android.settings.members.MembersState(agency.android.client.reading.Reading.Complete(listOf(
            agency.android.client.organization.members.OrgPeople("acme", emptyList(), emptyList(), emptyList()))), emptyMap()) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads(members = people, history = history))
        assertEquals(listOf("members", "history"), rows(sections, SettingsGroup.ORG))
    }

    @Test fun theDevicesAreFirstInTheSecurityGroup() {
        val list = agency.android.client.pairing.DeviceList(emptyList(), emptyList())
        val devices = agency.android.settings.devices.DevicesState(agency.android.client.reading.Reading.Complete(list)) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads(devices = devices))
        assertEquals(SettingsGroup.SECURITY, sections.first().group)
        assertEquals(listOf("browsers"), rows(sections, SettingsGroup.SECURITY))
    }

    @Test fun whereNoticesAreSentIsTheNoticesGroupsRowAndOnlyWhenItsReadIsThere() {
        val list = agency.android.client.notices.DestinationList(emptyList())
        val places = agency.android.settings.HomeReadState(agency.android.client.reading.Reading.Complete(list)) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads(destinations = places))
        assertEquals(listOf("notices"), rows(sections, SettingsGroup.NOTICES))
        assertEquals(emptyList<String>(), rows(settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads()), SettingsGroup.NOTICES))
    }

    @Test fun thePluginsFollowTheHistoryInTheOrgGroupAndOnlyWhenTheirReadIsThere() {
        val list = agency.android.client.organization.plugins.PluginListRead.Ready(emptyList())
        val plugins = agency.android.settings.plugins.PluginsState(agency.android.client.reading.Reading.Complete(list), emptyMap(), emptyMap(), {}) { _, _ -> }
        val page = agency.android.client.organization.history.HistoryPage("acme", emptyList(), false)
        val source = agency.android.client.organization.history.OrgHistorySource { _, _ -> agency.android.client.organization.history.HistoryRead.Ready(page) }
        val history = agency.android.settings.history.HistoryState(agency.android.client.reading.Reading.Complete(listOf(page)), emptyMap(), source) {}
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads(history = history, plugins = plugins))
        assertEquals(listOf("history", "plugins"), rows(sections, SettingsGroup.ORG))
        assertEquals(emptyList<String>(), rows(settingsSections(HostState(address = "https://node.example", nodeFacts = facts), words, voice, SettingsReads()), SettingsGroup.ORG))
    }

    @Test fun theSecurityGroupIsTheBrowsersThenTheConfirmationThenTheRecoveryKeyAndALeftOutRowLeavesTheOthersInPlace() {
        val browsers = SettingsRow("browsers", "Browsers and apps", null, Reading.Complete("3")) {}
        val confirm = SettingsRow("confirm", "Confirm before deciding", null, Reading.Complete("Ask")) {}
        val recovery = SettingsRow("recoveryKey", "Recovery key", null, Reading.Complete("Made")) {}
        assertEquals(listOf("browsers", "confirm", "recoveryKey"), securityRows(browsers, confirm, recovery).map { it.id })
        assertEquals(listOf("browsers", "recoveryKey"), securityRows(browsers, null, recovery).map { it.id })
        assertEquals(listOf("browsers", "confirm"), securityRows(browsers, confirm, null).map { it.id })
        assertEquals(listOf("confirm", "recoveryKey"), securityRows(null, confirm, recovery).map { it.id })
        assertEquals(emptyList<String>(), securityRows(null, null, null).map { it.id })
    }

    @Test fun aGuestHasNoNodeRowAndNoPeopleRowAndItsGroupsHaveNoRow() {
        val sections = settingsSections(HostState(address = "https://node.example", nodeFacts = null), words, voice, SettingsReads())
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.SECURITY))
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.CONNECTIONS))
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.ORG))
        assertEquals(emptyList<String>(), rows(sections, SettingsGroup.NOTICES))
        assertEquals(listOf("voice"), rows(sections, SettingsGroup.INPUT))
    }
}
