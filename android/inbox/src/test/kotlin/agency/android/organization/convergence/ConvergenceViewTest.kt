package agency.android.organization.convergence

import agency.android.client.inbox.ReasonCode
import agency.android.client.organization.convergence.*
import agency.android.organization.OrganizationWords
import java.time.Instant
import java.util.Locale
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The words of the section are the web's, and every sentence is made from what the node said and nothing else (agency#4289). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class ConvergenceViewTest {
    private val now = Instant.parse("2026-12-13T09:10:00Z")
    private val ja = OrganizationWords.forLanguage("ja")
    private val en = OrganizationWords.forLanguage("en")

    private fun view(answer: OrgConvergence, words: OrganizationWords = ja, locale: Locale = Locale.JAPANESE) = convergenceView(answer, now, locale, words)

    @Test fun theNewestVersionIsSaidWithSinceWhenItWasHeldWhenTheNodeSaidAndWithoutItWhenNot() {
        assertEquals("最新の変更は#7です（10 分前から）。", view(answer()).newest)
        assertEquals("最新の変更は#7です。", view(answer(since = null)).newest)
        assertEquals("The newest change is #7, held since 10 minutes ago.", view(answer(), en, Locale.ENGLISH).newest)
        assertEquals("a time that is not a UTC time is not said", "最新の変更は#7です。", view(answer(since = "yesterday")).newest)
    }

    @Test fun aNodeIsAtTheNewestOrBehindItAndSaysWhenItTookTheVersionOnlyWhenItSaidSo() {
        val nodes = view(answer()).nodes
        assertEquals("#7まで反映（最新）", nodes[0].version)
        assertEquals("10 分前に受け取りました", nodes[0].tookAt)
        assertEquals("#6まで反映（最新は#7）", nodes[1].version)
        assertNull(nodes[1].tookAt)
        assertEquals(listOf("Home", "Lab", "Gone", "Old"), nodes.map { it.label })
        assertEquals(listOf(true, false, false, false), nodes.map { it.isHome })
        assertEquals(listOf("https://home.example", "https://lab.example", "https://gone.example", "https://old.example"), nodes.map { it.origin })
    }

    @Test fun aNodeIsLateWhenTheNodeSaysSoAndNeverByThisAppsOwnSum() {
        val nodes = view(answer()).nodes
        assertEquals(listOf(false, true, false, false), nodes.map { it.isLate })
        assertNull(nodes[0].late)
        assertEquals("10 分以上遅れています", nodes[1].late)
        // Behind the newest by many versions, and not said to be late: not drawn late.
        val behind = answer().copy(nodes = listOf(ConvergenceNode("https://a.example", "A", false, NodeConvergenceState.Read(1, null, false, emptyList()))))
        assertFalse(view(behind).nodes.single().isLate)
        assertNull(view(behind).nodes.single().late)
        // Said to be late while at the newest: drawn late, as the node says.
        val said = answer().copy(nodes = listOf(ConvergenceNode("https://a.example", "A", false, NodeConvergenceState.Read(7, null, true, emptyList()))))
        assertTrue(view(said).nodes.single().isLate)
    }

    @Test fun aTeamIsSaidByItsStateAndOneThatIsNotKnownIsNotDrawn() {
        val nodes = view(answer()).nodes
        assertEquals(listOf(TeamView("app", "動いています（#7まで反映済み）")), nodes[0].teams)
        assertEquals(listOf(
            TeamView("app", "動いています（どの変更まで反映したかは、まだ返していません）"),
            TeamView("site", "動いていません: 起動しないか、応答しません"),
            TeamView("docs", "このノードに置かれていますが、動かす設定がありません")), nodes[1].teams)
    }

    @Test fun aNodeThatCouldNotBeReadSaysWhyInTheWebsWordsByCodeAndInTheNodesOwnWhenTheCodeIsNotKnown() {
        fun body(code: ReasonCode, reason: String = "node sentence") = view(answer().copy(nodes = listOf(
            ConvergenceNode("https://a.example", "A", false, NodeConvergenceState.Unreachable(reason, code))))).nodes.single().body
        assertEquals("このノードは、そのノードから答えを得られませんでした。", body(ReasonCode.COULD_NOT_REACH))
        assertEquals("そのノードがエラーを返しました。", body(ReasonCode.REFUSED))
        assertEquals("そのノードは、どの変更まで反映したかを返しません。", body(ReasonCode.NOT_SERVED))
        assertEquals("そのノードが返した答えは、使えませんでした。", body(ReasonCode.BAD_ANSWER))
        assertEquals("このノードは、まだそのノードに問い合わせていません。", body(ReasonCode.NOT_ASKED))
        assertEquals("a newer node's sentence", body(ReasonCode.UNKNOWN, "a newer node's sentence"))
        assertFalse("a known code draws none of the node's text", body(ReasonCode.REFUSED, "node sentence")!!.contains("node sentence"))
    }

    @Test fun aNodeOfAnOlderReleaseSaysTheReleaseAndHowToSeeItsVersion() {
        val old = view(answer()).nodes[3]
        assertEquals("そのノードのリリース 0.4.1 は、どの変更まで反映したかを返しません。そのノードを更新すると表示されます。", old.body)
        assertNull(old.version)
        assertTrue(old.teams.isEmpty())
    }

    @Test fun theHomeNodeIsMarkedAsThisNode() {
        val words = ja.text("convergence.thisNode")
        assertEquals("このノード", words)
        assertEquals("Home", view(answer()).nodes[0].label)
        assertTrue(view(answer()).nodes[0].isHome)
    }
}
