package agency.android.settings.history

import agency.android.client.node.Failure
import agency.android.client.organization.history.*
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class HistoryPaneTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private val now = Instant.parse("2026-11-10T12:00:00Z")
    private val signed = Instant.parse("2026-11-10T09:00:00Z")

    private fun kept(version: Long, signature: SignatureCheck = SignatureCheck.VALID, signedBy: String? = "root key ab12", follows: Boolean? = true,
        compared: Long? = null, changes: List<String> = emptyList(), unit: String? = null, agent: String? = null) = HistoryEntry(version, true, signed, signature, signedBy, follows, compared, changes, unit, agent)
    private fun gap(version: Long) = HistoryEntry(version, false, null, null, null, null, null, emptyList())
    private fun page(org: String, vararg entries: HistoryEntry, more: Boolean = false) = HistoryPage(org, entries.toList(), more)
    private val none = { _: String, _: Long -> HistoryRead.Failed(Failure.TRANSPORT) as HistoryRead }

    private fun show(vararg pages: HistoryPage, mostHeld: Int = 2_000, isEnded: Boolean = false, onSignInEnded: () -> Unit = {},
        readPage: (String, Long) -> HistoryRead = none) = compose.setContent {
        InboxTheme {
            HistoryPane(pages.toList(), mapOf("acme" to "Acme", "globex" to "Globex"), words, readPage, reads = EmptyCoroutineContext, now = { now }, mostHeld = mostHeld,
                isEnded = isEnded, onSignInEnded = onSignInEnded)
        }
    }

    @Test fun aKeptVersionSaysWhenItWasSignedByWhichKeyWhatTheSignatureShowedAndWhatItChanged() {
        show(page("acme", kept(1, changes = listOf("add member carol", "set budget"))))
        compose.onNodeWithText("Version 1").assertExists()
        compose.onNodeWithText("signed 3 hours ago").assertExists()
        compose.onNodeWithText("by root key ab12").assertExists()
        compose.onNodeWithText("The signature is valid").assertExists()
        compose.onNodeWithText("• add member carol").assertExists()
        compose.onNodeWithText("• set budget").assertExists()
        compose.onNodeWithTag("fork-1").assertDoesNotExist()
    }

    @Test fun theVerdictIsTheNodesWordAndAKeyIsNamedBesideAValidSignatureOnly() {
        show(page("acme", kept(1, SignatureCheck.INVALID, signedBy = "root key cd34", follows = null), kept(2, SignatureCheck.NOT_CHECKED, signedBy = "root key ef56", follows = null)))
        compose.onNodeWithText("The signature is not valid: the version was changed after it was signed, or was never signed by the org’s root").assertExists()
        compose.onNodeWithText("The signature was not checked: the version before it is not kept here").assertExists()
        compose.onNodeWithText("The signature is valid").assertDoesNotExist()
        compose.onNodeWithText("by root key cd34").assertDoesNotExist()
        compose.onNodeWithText("by root key ef56").assertDoesNotExist()
    }

    @Test fun aVersionSignedByAnAgentIsDrawnWithTheNodesLineAsItIsSoThatItStartsWithAgent() {
        show(page("acme", kept(1, signedBy = "agent builder-7 (root key ab12)")))
        compose.onNodeWithText("by agent builder-7 (root key ab12)").assertExists()
        compose.onNodeWithText("by root key ab12").assertDoesNotExist()
    }

    @Test fun aVersionAnAgentOrAUnitSignedIsNeverDrawnLikeOneTheRootSignedAndEachIsDrawnWithTheNodesLineAsItIs() {
        // The lines as the node writes them (crates/agency-core/src/audit.rs). The unit and the agent come with the entry and are not drawn apart from the line: no new words, no new look.
        val root = "root key 3f9c-a1b2"
        val unit = "alice, with key 77d0-e4c5 of unit dev, marked by the root’s node"
        val agent = "agent scout, with key 3f9c-a1b2 of unit dev, marked by the root’s node, asked as \"staffing\""
        val recovery = "recovery key 9a9a-1111"
        show(page("acme", kept(1, signedBy = root), kept(2, signedBy = unit, unit = "dev"), kept(3, signedBy = agent, unit = "dev", agent = "scout"), kept(4, signedBy = recovery)))
        listOf(root, unit, agent, recovery).forEach { compose.onNodeWithText("by $it").assertExists() }
        assertEquals("four lines, no two alike", 4, listOf(root, unit, agent, recovery).toSet().size)
        compose.onNodeWithText("dev").assertDoesNotExist()
        compose.onNodeWithText("scout").assertDoesNotExist()
        compose.onAllNodesWithText("The signature is valid").assertCountEquals(4)
    }

    @Test fun aForkIsDrawnWhateverTheSignatureIsAndAnAbsentFlagSaysNothing() {
        show(page("acme", kept(1, follows = false), kept(2, SignatureCheck.INVALID, follows = false), kept(3, follows = null), kept(4, follows = true)))
        compose.onNodeWithTag("fork-1").assertExists()
        compose.onNodeWithTag("fork-2").assertExists()
        compose.onNodeWithTag("fork-3").assertDoesNotExist()
        compose.onNodeWithTag("fork-4").assertDoesNotExist()
        compose.onAllNodesWithText("It does not follow the version before it: the history forks here.").assertCountEquals(2)
    }

    @Test fun aVersionTheNodeDoesNotKeepIsListedAsAGapAndSaysNothingOfASignature() {
        show(page("acme", kept(1), gap(2), kept(3, compared = 1)))
        compose.onNodeWithText("Version 2").assertExists()
        compose.onNodeWithText("This node does not keep this version.").assertExists()
        compose.onNodeWithTag("signature-2").assertDoesNotExist()
        compose.onNodeWithText("Its changes are counted from version 1, since the versions between are not kept here.").assertExists()
    }

    @Test fun aVersionWithNoChangeSaysSoAndAnOrgWithNoVersionSaysSo() {
        show(page("acme", kept(1)))
        compose.onNodeWithText("No change is listed.").assertExists()
    }

    @Test fun anEmptyOrgSaysTheNodeKeepsNoVersion() {
        show(page("acme"))
        compose.onNodeWithText("The node keeps no version of this org.").assertExists()
        compose.onNodeWithTag("history-more").assertDoesNotExist()
    }

    @Test fun theChangesAreDrawnAsPlainTextWithNoLink() {
        show(page("acme", kept(1, changes = listOf("see https://evil.example now"))))
        val node = compose.onNodeWithText("• see https://evil.example now").fetchSemanticsNode()
        assertFalse(node.config.contains(SemanticsActions.OnClick))
        assertFalse(node.config.contains(SemanticsActions.OnLongClick))
    }

    @Test fun laterVersionsAreAskedForAfterTheLastOneHeldAndAppendedInOrder() {
        val asked = mutableListOf<Pair<String, Long>>()
        show(page("acme", kept(1), kept(2), more = true), readPage = { org, after ->
            asked += org to after
            HistoryRead.Ready(page(org, kept(3), kept(4)))
        })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Version 4").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(listOf("acme" to 2L), asked)
        compose.onNodeWithTag("history-more").assertDoesNotExist()
        compose.onNodeWithText("Version 1").assertExists()
    }

    @Test fun aLaterPageThatFailsSaysSoOffersToTryAgainAndNeverReadsAsTheEnd() {
        var answer: HistoryRead = HistoryRead.Failed(Failure.TRANSPORT)
        show(page("acme", kept(1), more = true), readPage = { _, _ -> answer })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Try again").assertExists()
        compose.onNodeWithText("Version 2").assertDoesNotExist()
        answer = HistoryRead.Ready(page("acme", kept(2)))
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Version 2").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Could not be read.").assertDoesNotExist()
    }

    @Test fun aPageThatDoesNotContinueTheOnesHeldOrIsForAnotherOrgIsNotTaken() {
        show(page("acme", kept(1), more = true), readPage = { org, _ -> HistoryRead.Ready(page(org, kept(5))) })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Version 5").assertDoesNotExist()
    }

    @Test fun aPageOfAnotherOrgIsNotTakenWhateverItsVersionsAre() {
        show(page("acme", kept(1), more = true), readPage = { _, _ -> HistoryRead.Ready(page("globex", kept(2))) })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Version 2").assertDoesNotExist()
    }

    @Test fun anEmptyPageIsNotTakenAndReadsAsAFailureNeverAsTheEnd() {
        show(page("acme", kept(1), more = true), readPage = { org, _ -> HistoryRead.Ready(page(org, more = true)) })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("history-more").assertExists()
    }

    @Test fun aLaterPageWithNoEntriesAndNoMoreLeavesThePaneFailedWithItsRetryNeverAtTheEnd() {
        show(page("acme", kept(1), more = true), readPage = { org, _ -> HistoryRead.Ready(page(org, more = false)) })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("history-more").assertExists()
        compose.onNodeWithText("Try again").assertExists()
    }

    @Test fun aVersionTheNodeDoesNotKeepDrawsNothingOfASignatureAFlagOrChangesWhateverItCarries() {
        show(page("acme", gap(1), HistoryEntry(2, false, signed, SignatureCheck.VALID, "root key zz", false, 1, listOf("a change"))))
        compose.onAllNodesWithText("This node does not keep this version.").assertCountEquals(2)
        compose.onNodeWithTag("signature-1").assertDoesNotExist()
        compose.onNodeWithTag("signature-2").assertDoesNotExist()
        compose.onNodeWithTag("fork-2").assertDoesNotExist()
        compose.onNodeWithText("No change is listed.").assertDoesNotExist()
        compose.onNodeWithText("• a change").assertDoesNotExist()
        compose.onNodeWithText("by root key zz").assertDoesNotExist()
        compose.onNodeWithText("signed 3 hours ago").assertDoesNotExist()
    }

    @Test fun aLaterPageThatAnswersASignInEndSaysSoAndOnlyThat() {
        var ended = 0
        show(page("acme", kept(1), more = true), onSignInEnded = { ended++ }, readPage = { _, _ -> HistoryRead.Failed(Failure.NOT_ADMITTED) })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(1, ended)
    }

    @Test fun aLaterPageThatFailsAnotherWayDoesNotSayTheSignInEnded() {
        var ended = 0
        show(page("acme", kept(1), more = true), onSignInEnded = { ended++ }, readPage = { _, _ -> HistoryRead.Failed(Failure.TRANSPORT) })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(0, ended)
    }

    @Test fun onceTheSignInEndedThePaneKeepsTheFailureAndOffersNoMoreToReadAgain() {
        show(page("acme", kept(1), more = true), isEnded = true)
        compose.onNodeWithTag("history-more").assertDoesNotExist()
    }

    @Test fun whileTheSignInHasNotEndedThePaneOffersTheLaterVersions() {
        show(page("acme", kept(1), more = true), isEnded = false)
        compose.onNodeWithTag("history-more").assertExists()
    }

    @Test fun aPickerStandsOnlyWhereThereIsMoreThanOneOrg() {
        show(page("acme", kept(1)))
        compose.onNodeWithTag("history-org-acme").assertDoesNotExist()
    }

    @Test fun aPageThatWouldGoPastTheBoundOfVersionsHeldIsNotTaken() {
        show(page("acme", kept(1), kept(2), more = true), mostHeld = 3, readPage = { org, _ -> HistoryRead.Ready(page(org, kept(3), kept(4))) })
        compose.onNodeWithTag("history-more").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Could not be read.").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("Version 3").assertDoesNotExist()
    }

    @Test fun theOrgIsChosenAmongTheOnesTheOwnerCanRead() {
        show(page("acme", kept(1)), page("globex"))
        compose.onNodeWithTag("history-org-acme").assertExists()
        compose.onNodeWithText("Version 1").assertExists()
        compose.onNodeWithTag("history-org-globex").performClick()
        compose.onNodeWithText("Version 1").assertDoesNotExist()
        compose.onNodeWithText("The node keeps no version of this org.").assertExists()
    }
}
