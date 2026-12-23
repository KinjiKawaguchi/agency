package agency.android.app.settings.members

import agency.android.client.organization.members.*
import agency.android.client.reading.Failure
import agency.android.client.reading.Missing
import agency.android.client.reading.MissingState
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.settings.*
import agency.android.settings.members.MembersReading
import agency.android.settings.members.MembersState
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MembersSettingsRowTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private var retried = 0

    private fun member(id: String) = OrgMember(id, id.replaceFirstChar { it.uppercase() }, MemberRole.MEMBER, null, false, null, emptyList())
    private fun people(org: String, vararg ids: String) = OrgPeople(org, ids.map(::member), emptyList(), emptyList())
    private fun state(reading: MembersReading) = MembersState(reading, mapOf("acme" to "Acme", "globex" to "Globex")) { retried++ }
    private fun row(reading: MembersReading) = membersSettingsRow(state(reading), words)

    @Test fun noReadsAtAllAndAReadInProgressHaveNoRowYet() {
        assertNull(membersSettingsRow(null, words))
        assertNull(row(Reading.Loading))
    }

    @Test fun anOwnerOfNoReadableOrgHasNoRow() {
        assertNull(row(Reading.Complete(emptyList())))
    }

    @Test fun theValueIsTheCountOfPeopleOverEveryOrgOfAWholeRead() {
        val one = row(Reading.Complete(listOf(people("acme", "alice", "bob"), people("globex", "carol"))))!!
        assertEquals("members", one.id)
        assertEquals("Members", one.title)
        assertEquals(Reading.Complete("3 people"), one.value)
        assertEquals(Reading.Complete("0 people"), row(Reading.Complete(listOf(people("acme"))))!!.value)
    }

    @Test fun theAgentsAreCountedInTheValueOnlyWhenEveryOrgHasACountOfThem() {
        val acme = people("acme", "alice").copy(agents = 9)
        val globex = people("globex", "bob")
        assertEquals(Reading.Complete("People 2, agents 9"), row(Reading.Complete(listOf(acme, globex.copy(agents = 0))))!!.value)
        assertEquals(Reading.Complete("2 people"), row(Reading.Complete(listOf(acme, globex)))!!.value)
    }

    @Test fun aReadThatIsOnlyInPartKeepsTheRowAndSaysItCouldNotBeReadNeverACount() {
        val part = Reading.Partial(listOf(people("acme", "alice")), listOf(Missing("globex", MissingState.Unreadable, "TRANSPORT")))
        val row = row(part)!!
        assertTrue(row.value is Reading.Unreadable)
    }

    @Test fun aFailureOfEveryOrgKeepsTheRowSoThatAnOutageDoesNotLoseIt() {
        val row = row(Reading.Unreadable(listOf(Failure("TRANSPORT", "acme"))))!!
        assertTrue(row.value is Reading.Unreadable)
    }

    @Test fun theOpenRowShowsThePeopleOfTheChosenOrgAndAFailedReadOffersToReadAgain() {
        fun open(reading: MembersReading) {
            val row = row(reading)!!
            compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(row))), words, true) } }
            compose.onNodeWithText("Members").performClick()
        }
        open(Reading.Complete(listOf(people("acme", "alice"))))
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithText("Read again").assertDoesNotExist()
    }

    @Test fun anOpenRowOfAFailedReadSaysSoAndReadsAgainOnRequest() {
        val row = row(Reading.Unreadable(listOf(Failure("TRANSPORT", "acme"))))!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(row))), words, true) } }
        compose.onNodeWithText("Members").performClick()
        compose.onNodeWithText("Could not be read.").assertExists()
        compose.onNodeWithText("This org has no members.").assertDoesNotExist()
        compose.onNodeWithText("Read again").performClick()
        assertEquals(1, retried)
    }

    @Test fun anOpenRowOfAPartialReadShowsTheOrgsThatWereReadAndSaysTheRestCouldNotBe() {
        val part = Reading.Partial(listOf(people("acme", "alice")), listOf(Missing("globex", MissingState.Unreadable, "TRANSPORT")))
        val row = row(part)!!
        compose.setContent { InboxTheme { SettingsScreen(listOf(SettingsSection(SettingsGroup.ORG, listOf(row))), words, true) } }
        compose.onNodeWithText("Members").performClick()
        compose.onNodeWithText("Alice").assertExists()
        compose.onNodeWithText("Could not be read.").assertExists()
    }
}
