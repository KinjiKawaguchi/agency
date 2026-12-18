package agency.android.app.settings.account

import agency.android.app.desk.HostState
import agency.android.app.settings.SettingsReads
import agency.android.app.settings.settingsSections
import agency.android.app.snapshot
import agency.android.client.inbox.InboxSnapshot
import agency.android.client.reading.Reading
import agency.android.inbox.inboxReading
import agency.android.settings.SettingsGroup
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import org.junit.Assert.*
import org.junit.Test

class AccountSettingsRowTest {
    private val words = SettingsWords.forLanguage("en")
    private val voice = SettingsRow("voice", "Voice", null, null) {}

    @Test fun theRowIsNamedWithTheWebsWordAndItsValueIsTheNameTheNodeGave() {
        val row = accountSettingsRow(HostState(read = inboxReading(snapshot())), words) {}!!
        assertEquals("account", row.id)
        assertEquals("Account", row.title)
        assertNull("the web says nothing of this row beside its name", row.about)
        assertEquals(Reading.Complete("Alice"), row.value)
    }

    @Test fun thereIsNoRowUntilTheReadIsWholeAndNoneForAGuest() {
        assertNull(accountSettingsRow(HostState(read = Reading.Loading), words) {})
        assertNull(accountSettingsRow(HostState(read = Reading.Unreadable(emptyList())), words) {})
        assertNull("a read in part does not say a name", accountSettingsRow(HostState(read = Reading.Partial(snapshot(), emptyList())), words) {})
        val guest = snapshot().let { InboxSnapshot(it.me.copy(isGuest = true), it.teams) }
        assertNull(accountSettingsRow(HostState(read = inboxReading(guest)), words) {})
    }

    @Test fun theRowIsTheFirstOfTheConnectionsGroupWhenThereIsOne() {
        val member = settingsSections(HostState(read = inboxReading(snapshot())), words, voice, SettingsReads())
        assertEquals("account", member.first { it.group == SettingsGroup.CONNECTIONS }.rows.first().id)
        val before = settingsSections(HostState(read = Reading.Loading), words, voice, SettingsReads())
        assertTrue(before.first { it.group == SettingsGroup.CONNECTIONS }.rows.none { it.id == "account" })
    }
}
