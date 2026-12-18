package agency.android.app.settings.account

import agency.android.app.desk.HostState
import agency.android.app.settings.SettingsReads
import agency.android.app.settings.settingsSections
import agency.android.app.snapshot
import agency.android.client.reading.Reading
import agency.android.inbox.inboxReading
import agency.android.settings.SettingsGroup
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import org.junit.Assert.*
import org.junit.Test

class AccountSettingsRowTest {
    private val words = SettingsWords.forLanguage("en")

    @Test fun theRowIsNamedWithTheWebsWordAndItsValueFollowsTheInboxRead() {
        val whole = accountSettingsRow(HostState(read = inboxReading(snapshot())), words) {}
        assertEquals("account", whole.id)
        assertEquals("Account", whole.title)
        assertNull("the web says nothing of this row beside its name", whole.about)
        assertEquals(Reading.Complete("Alice"), whole.value)
        assertEquals(Reading.Loading, accountSettingsRow(HostState(read = Reading.Loading), words) {}.value)
        assertTrue(accountSettingsRow(HostState(read = Reading.Unreadable(emptyList())), words) {}.value is Reading.Unreadable)
        assertTrue("a read in part does not say a name", accountSettingsRow(HostState(read = Reading.Partial(snapshot(), emptyList())), words) {}.value is Reading.Unreadable)
    }

    @Test fun theRowIsTheFirstOfTheConnectionsGroup() {
        val sections = settingsSections(HostState(read = inboxReading(snapshot())), words, SettingsRow("voice", "Voice", null, null) {}, SettingsReads())
        assertEquals("account", sections.first { it.group == SettingsGroup.CONNECTIONS }.rows.first().id)
    }
}
