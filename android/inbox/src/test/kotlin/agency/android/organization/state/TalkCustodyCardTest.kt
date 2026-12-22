package agency.android.organization.state

import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.organization.*
import kotlin.coroutines.EmptyCoroutineContext
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.custody.*
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The card of who may write to a team's agents, over a node that answers what the test says: who is shown it, what it draws, and what it sends. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja")
class TalkCustodyCardTest {
    @get:Rule val compose = createComposeRule()

    @Test fun nobodyButTheOwnerOfTheRootIsShownACard() {
        val source = Custody(offered = false)
        show(source, listOf("hardware"))
        compose.onNodeWithTag("talk-custody").assertDoesNotExist()
        assertEquals(0, source.reads)
    }

    @Test fun aUnitThatIsNoTeamHasNoCardAndNeitherHasANodeThatSaysNo() {
        show(Custody(), listOf("hardware"), isTeam = false)
        compose.onNodeWithTag("talk-custody").assertDoesNotExist()
    }

    @Test fun aNodeThatSaysNoTakesTheCardAway() {
        val source = Custody(read = TalkCustodyRead.Denied)
        show(source, listOf("hardware"))
        compose.waitUntil { source.reads > 0 }
        compose.waitForIdle()
        compose.onNodeWithTag("talk-custody").assertDoesNotExist()
    }

    @Test fun aReadThatFailsSaysSoWithNoSettingAndNoButton() {
        show(Custody(read = TalkCustodyRead.Failed(Failure.TRANSPORT)), listOf("hardware"))
        compose.onNodeWithTag("talk-custody-retry").assertExists()
        compose.onNodeWithTag("talk-custody-now").assertDoesNotExist()
        compose.onNodeWithTag("talk-custody-change").assertDoesNotExist()
    }

    @Test fun eachSettingOfTheChartIsSaidWithItsOwnWayToChangeIt() {
        show(Custody(), null)
        compose.onNodeWithTag("talk-custody-now").assertTextEquals("組織はまだ決めていません。チームのノードの設定に従います。")
        compose.onNodeWithText("ブラウザからも書けるようにする").assertExists()
        compose.onNodeWithText("あなたのブラウザと同じマシンで", substring = true).assertExists()
    }

    @Test fun browsersTooOffersTheHardwareOnlyWithNoCautionAndAsksForIt() {
        val source = Custody()
        show(source, listOf("hardware", "browser"))
        compose.onNodeWithText("あなたのブラウザと同じマシンで", substring = true).assertDoesNotExist()
        compose.onNodeWithText("ハードウェアだけにする").performClick()
        compose.waitUntil { source.asked.isNotEmpty() }
        assertEquals(listOf(false), source.asked)
    }

    @Test fun aHeldAnswerIsDrawnAsWaitingAndTheSettingStaysTheChartsWithNoButton() {
        val source = Custody(write = OrgChangeWrite.Held("h"))
        source.onSet = { source.read = TalkCustodyRead.Ready(HeldTalkCustody("1", true)) }
        show(source, listOf("hardware"))
        compose.onNodeWithTag("talk-custody-change").performClick()
        compose.waitUntil { compose.onAllNodesWithTag("talk-custody-held").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("talk-custody-held").assertTextContains("署名されると、ブラウザからも書けます。", substring = true)
        compose.onNodeWithTag("talk-custody-now").assertTextEquals("鍵をハードウェアに置くブラウザやアプリだけ。")
        compose.onNodeWithTag("talk-custody-change").assertDoesNotExist()
        assertEquals(listOf(true), source.asked)
    }

    @Test fun theLineOfAChangeJustAskedForStandsWhileTheReadAfterItDoesNotCome() {
        val source = Custody(write = OrgChangeWrite.Held("h"))
        source.onSet = { source.read = TalkCustodyRead.Failed(Failure.TRANSPORT) }
        show(source, listOf("hardware"))
        compose.onNodeWithTag("talk-custody-change").performClick()
        compose.waitUntil { source.reads > 1 }
        compose.waitForIdle()
        compose.onNodeWithTag("talk-custody-held").assertTextContains("署名されると、ブラウザからも書けます。", substring = true)
        compose.onNodeWithTag("talk-custody-change").assertDoesNotExist()
    }

    @Test fun aChangeSignedAtOnceAsksForTheChartAgain() {
        var stale = 0
        val source = Custody(write = OrgChangeWrite.Changed(3))
        show(source, listOf("hardware", "browser")) { stale++ }
        compose.onNodeWithTag("talk-custody-change").performClick()
        compose.waitUntil { stale > 0 }
        assertEquals(1, stale)
    }

    @Test fun aChangeThatStoppedWaitingAsksForTheChartAgain() {
        var stale = 0
        val source = Custody(read = TalkCustodyRead.Ready(HeldTalkCustody("1", true)))
        show(source, listOf("hardware")) { stale++ }
        compose.onNodeWithTag("talk-custody-held").assertExists()
        assertEquals(0, stale)
        source.read = TalkCustodyRead.Ready(null)
        compose.mainClock.advanceTimeBy(16_000)
        compose.waitUntil { stale > 0 }
        compose.onNodeWithTag("talk-custody-held").assertDoesNotExist()
    }

    @Test fun aBusyNodeAndARefusalAreSaidAndARefusalThatStandsLocksTheButton() {
        val source = Custody(write = OrgChangeWrite.Refused(503, ""))
        show(source, listOf("hardware"))
        compose.onNodeWithTag("talk-custody-change").performClick()
        compose.waitUntil { compose.onAllNodesWithTag("talk-custody-outcome").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("talk-custody-outcome").assertTextContains("ノードが混み合っています", substring = true)
        compose.onNodeWithTag("talk-custody-change").assertIsEnabled()
        source.write = OrgChangeWrite.Refused(403, "")
        compose.onNodeWithTag("talk-custody-change").performClick()
        compose.waitUntil { source.asked.size == 2 }
        compose.waitForIdle()
        compose.onNodeWithTag("talk-custody-outcome").assertTextContains("変更できませんでした。", substring = true)
        compose.onNodeWithTag("talk-custody-change").assertIsNotEnabled()
    }

    @Test fun thePageShowsTheCardOfATeamOnItsStateTabWithTheChartsSettingAndReadsOnlyThere() {
        val source = Custody()
        open(source, ChartTeam("node", listOf("hardware", "browser")))
        compose.onNodeWithTag("talk-custody-now").assertTextEquals("鍵をハードウェアに置くアプリに加えて、ブラウザからも。")
        compose.onNodeWithText("目標").performClick()
        val read = source.reads
        compose.mainClock.advanceTimeBy(60_000)
        compose.waitForIdle()
        assertEquals(read, source.reads)
    }

    @Test fun thePageOfAUnitThatIsNoTeamAsksNothingAndShowsNoCard() {
        val source = Custody()
        open(source, null)
        compose.onNodeWithTag("talk-custody").assertDoesNotExist()
        assertEquals(0, source.reads)
    }

    private fun open(source: Custody, team: ChartTeam?) {
        val organizations = object : Organizations {
            override val account = "alice"
            override val isGuest = false
            override val organizations = listOf(OrganizationRef("acme", "Acme"))
            override fun chart(org: String) = ChartRead.Ready(chart().copy(units = listOf(unit("App").copy(team = team))))
            override val unitPage = UnitPageReads(object : UnitStates {
                override fun view(org: String, team: String): UnitRead<TeamView> = UnitRead.Denied
                override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Denied
            }, talkCustody = source)
        }
        compose.setContent { InboxTheme { OrganizationTreeRoute("session", { organizations }, null, EmptyCoroutineContext) } }
        compose.onNodeWithText("App").performClick()
        compose.waitForIdle()
    }

    private fun show(source: Custody, custody: List<String>?, isTeam: Boolean = true, onStale: () -> Unit = {}) {
        compose.setContent {
            InboxTheme {
                val words = agency.android.organization.OrganizationWords.forLanguage("ja")
                rememberTalkCustodyControls(source, "acme", "app", isTeam, true, Dispatchers.Unconfined, onStale)?.let { TalkCustodyCard(custody, it, words) }
            }
        }
        compose.waitForIdle()
    }

    private class Custody(private val offered: Boolean = true, var read: TalkCustodyRead = TalkCustodyRead.Ready(null),
        var write: OrgChangeWrite = OrgChangeWrite.Held("h")) : TeamTalkCustody {
        var reads = 0
        val asked = mutableListOf<Boolean>()
        var onSet: () -> Unit = {}
        override fun isOffered(org: String) = offered
        override fun read(org: String, team: String): TalkCustodyRead { reads++; return read }
        override fun set(org: String, team: String, letsBrowsers: Boolean): OrgChangeWrite { asked += letsBrowsers; onSet(); return write }
    }
}
