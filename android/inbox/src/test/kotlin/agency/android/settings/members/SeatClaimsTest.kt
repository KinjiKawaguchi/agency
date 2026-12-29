package agency.android.settings.members

import agency.android.client.held.HeldFields
import agency.android.client.organization.claims.*
import agency.android.client.organization.members.*
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.runtime.*
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The people who wait to take a seat and the seats' claim links, on the members pane. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class SeatClaimsTest {
    @get:Rule val compose = createComposeRule()
    private val words = SettingsWords.forLanguage("en")
    private val now = Instant.parse("2026-11-10T12:00:00Z")
    private val seat = OrgParty("finance", "Finance", null, emptyList(), emptyList())
    private val other = OrgParty("audit", "Audit", null, emptyList(), emptyList())
    private val acme = OrgPeople("acme", emptyList(), listOf(seat, other), emptyList(), canInvite = true)
    private val claim = WaitingClaim("acme.audit", "acme", "audit", "Audit", "Firefox on Windows", "3f2a-9c01-77be", now)
    private val asked = mutableListOf<String>()

    private fun state(
        waiting: ClaimsRead? = ClaimsRead.Ready(listOf(claim)), outcomes: Map<String, ClaimOutcome> = emptyMap(), sending: Set<String> = emptySet(),
    ) = SeatClaimsState(
        waiting, sending, outcomes, confirm = { asked += "confirm ${it.id}" }, reject = { asked += "reject ${it.id}" }, retry = { asked += "retry" },
        makeLink = { _, _, _ -> ClaimWrite.NotKnown },
    )

    private fun show(claims: SeatClaimsState, people: OrgPeople = acme) = compose.setContent {
        InboxTheme { MembersPane(listOf(people), emptyMap(), words, now = { now }, claims = claims) }
    }

    private fun press(tag: String) = compose.onNodeWithTag(tag).performSemanticsAction(SemanticsActions.OnClick)

    @Test fun someoneWhoWaitsIsShownWithTheCodeToCompareAndCanBeApprovedOrRefused() {
        show(state())
        compose.onNodeWithText("Firefox on Windows").assertExists()
        compose.onNodeWithText("3f2a-9c01-77be").assertExists()
        press("claim-confirm-acme.audit")
        press("claim-reject-acme.audit")
        assertEquals(listOf("confirm acme.audit", "reject acme.audit"), asked)
    }

    @Test fun aClaimOfAnotherOrgIsNotShownAndNoHeadingStandsForNone() {
        show(state(ClaimsRead.Ready(listOf(claim.copy(id = "globex.audit", org = "globex")))))
        compose.onNodeWithTag("claim-globex.audit").assertDoesNotExist()
        compose.onNodeWithText("Waiting for approval").assertDoesNotExist()
    }

    @Test fun aConfirmationTheRootKeyHasNotSignedIsSaidAndIsNotSentAgain() {
        val held = HeldChange("h1", "take seat audit", now, HeldFields("claimSeat", "acme", "take seat audit", member = "audit", device = "d-3f2a9c0177be"))
        show(state(), acme.copy(held = listOf(held)))
        compose.onNodeWithTag("claim-held-acme.audit").assertExists()
        compose.onNodeWithTag("claim-confirm-acme.audit").assertDoesNotExist()
        compose.onNodeWithTag("claim-reject-acme.audit").assertExists()
    }

    @Test fun aHeldConfirmationIsSaidOnItsClaimAndNotAgainInTheHeldList() {
        val held = HeldChange("h1", "take seat audit", now, HeldFields("claimSeat", "acme", "take seat audit", member = "audit", device = "d-3f2a9c0177be"))
        show(state(), acme.copy(held = listOf(held)))
        compose.onNodeWithTag("held-h1").assertDoesNotExist()
        compose.onAllNodesWithText("Waiting for the root key").assertCountEquals(1)
    }

    @Test fun aHeldConfirmationWithNoWaitingClaimIsListedWithTheSeatsName() {
        val held = HeldChange("h1", "take seat audit", now, HeldFields("claimSeat", "acme", "take seat audit", member = "audit", label = "Firefox", device = "d-3f2a9c0177be"))
        compose.setContent {
            InboxTheme {
                MembersPane(listOf(acme.copy(held = listOf(held))), emptyMap(), SettingsWords.forLanguage("ja"), now = { now }, claims = state(ClaimsRead.Ready(emptyList())))
            }
        }
        compose.onNodeWithTag("held-h1").assertTextContains("まだ参加していない人 Audit を", substring = true)
    }

    @Test fun aConfirmationHeldForAnEarlierPersonIsNotTheOneOfWhoWaitsNow() {
        val held = HeldChange("h1", "take seat audit", now, HeldFields("claimSeat", "acme", "take seat audit", member = "audit", label = "Safari", device = "d-aaaaaaaaaaaa"))
        show(state(), acme.copy(held = listOf(held)))
        compose.onNodeWithTag("claim-confirm-acme.audit").assertExists()
        compose.onNodeWithTag("claim-held-acme.audit").assertDoesNotExist()
        compose.onNodeWithTag("held-h1").assertExists()
    }

    @Test fun theNodesAnswerThatItHoldsTheConfirmationSaysSoBeforeTheListDoes() {
        show(state(outcomes = mapOf(claim.answerKey to ClaimOutcome.HELD)))
        compose.onNodeWithTag("claim-held-acme.audit").assertExists()
        compose.onNodeWithTag("claim-confirm-acme.audit").assertDoesNotExist()
    }

    @Test fun whileTheNodeAsksOnItsScreenThatIsSaidAndNothingIsConfirmedFromHere() {
        show(state(ClaimsRead.Ready(listOf(claim.copy(screenPrompt = ScreenPrompt.UP)))))
        compose.onNodeWithTag("claim-asking-acme.audit").assertTextEquals("Check on the Mac")
        compose.onNodeWithTag("claim-held-acme.audit").assertDoesNotExist()
        compose.onNodeWithTag("claim-confirm-acme.audit").assertDoesNotExist()
        compose.onNodeWithTag("claim-reject-acme.audit").assertExists()
    }

    @Test fun aHeldConfirmationTheNodeWouldAskAboutCanBeSentAgain() {
        show(state(ClaimsRead.Ready(listOf(claim.copy(screenPrompt = ScreenPrompt.READY)))))
        compose.onNodeWithTag("claim-held-acme.audit").assertExists()
        compose.onNodeWithTag("claim-asking-acme.audit").assertDoesNotExist()
        press("claim-confirm-acme.audit")
        assertEquals(listOf("confirm acme.audit"), asked)
    }

    @Test fun theClaimsAreReadAgainWhileThePromptIsUpAndThePeopleOnceTheClaimIsGone() {
        var reads = 0
        var changed = 0
        val claims = object : SeatClaims {
            override fun waiting(): ClaimsRead = ClaimsRead.Ready(if (++reads < 3) listOf(claim.copy(screenPrompt = ScreenPrompt.UP)) else emptyList())
            override fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink> = ClaimWrite.NotKnown
            override fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation> = ClaimWrite.NotKnown
            override fun reject(claim: String): ClaimWrite<Unit> = ClaimWrite.NotKnown
        }
        compose.setContent {
            InboxTheme { MembersPane(listOf(acme), emptyMap(), words, now = { now }, claims = rememberSeatClaims(Unit, claims, { changed++ }, Dispatchers.Unconfined)) }
        }
        compose.waitForIdle()
        repeat(4) {
            compose.mainClock.advanceTimeBy(PROMPT_POLL_MILLIS + 100)
            compose.waitForIdle()
        }
        assertEquals(3, reads)
        assertEquals(1, changed)
        compose.onNodeWithTag("claim-acme.audit").assertDoesNotExist()
    }

    /** Work that waits until the test runs it, in the order the test picks. */
    private class ByHand : CoroutineDispatcher() {
        val waiting = mutableListOf<Runnable>()
        override fun dispatch(context: CoroutineContext, block: Runnable) { waiting += block }
    }

    @Test fun anOlderReadThatFinishesAfterANewerOneDoesNotReplaceIt() {
        val asking = claim.copy(screenPrompt = ScreenPrompt.UP)
        // In the order the reads are run: the first one, then the newer one, then the older one.
        val answers = ArrayDeque(listOf(listOf(asking), listOf(asking.copy(pairingCode = "8d14-02c7-5ab9")), listOf(asking)))
        val claims = object : SeatClaims {
            override fun waiting(): ClaimsRead = ClaimsRead.Ready(answers.removeFirst())
            override fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink> = ClaimWrite.NotKnown
            override fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation> = ClaimWrite.NotKnown
            override fun reject(claim: String): ClaimWrite<Unit> = ClaimWrite.NotKnown
        }
        val io = ByHand()
        compose.setContent {
            InboxTheme { MembersPane(listOf(acme), emptyMap(), words, now = { now }, claims = rememberSeatClaims(Unit, claims, {}, io)) }
        }
        fun run(index: Int) {
            compose.runOnIdle { io.waiting.removeAt(index).run() }
            compose.waitForIdle()
        }
        compose.waitForIdle()
        run(0)
        compose.mainClock.advanceTimeBy(PROMPT_POLL_MILLIS + 100)
        compose.waitForIdle()
        // The poll's read waits. An answer is sent, and the read it starts finishes first.
        press("claim-reject-acme.audit")
        compose.waitForIdle()
        run(1)
        run(1)
        run(0)
        assertTrue(answers.isEmpty())
        compose.onNodeWithText("8d14-02c7-5ab9").assertExists()
        compose.onNodeWithText("3f2a-9c01-77be").assertDoesNotExist()
    }

    @Test fun whileAnAnswerIsSentItIsNotSentTwiceAndAFailureIsSaid() {
        show(state(outcomes = mapOf(claim.answerKey to ClaimOutcome.FAILED), sending = setOf("acme.audit")))
        compose.onNodeWithTag("claim-confirm-acme.audit").assertIsNotEnabled()
        compose.onNodeWithTag("claim-reject-acme.audit").assertIsNotEnabled()
        compose.onNodeWithText("This could not be sent.").assertExists()
    }

    @Test fun aSeatOffersItsLinkOnlyOnTheRootsNodeAndWhileNoOneWaitsForIt() {
        show(state())
        compose.onNodeWithTag("claim-link-finance").assertExists()
        compose.onNodeWithTag("claim-link-audit").assertDoesNotExist()
    }

    @Test fun aNodeWithoutTheRootKeyOffersNoLink() {
        show(state(ClaimsRead.Ready(emptyList())), acme.copy(canInvite = false))
        compose.onNodeWithTag("claim-link-finance").assertDoesNotExist()
    }

    @Test fun claimsThatCouldNotBeReadAreSaidAndNoSeatOffersALinkThatMightEndOne() {
        show(state(ClaimsRead.Failed(agency.android.client.node.Failure.TRANSPORT)))
        compose.onNodeWithTag("claims-unread").assertExists()
        compose.onNodeWithText("Read again").performSemanticsAction(SemanticsActions.OnClick)
        assertEquals(listOf("retry"), asked)
        compose.onNodeWithTag("claim-link-finance").assertDoesNotExist()
    }

    @Test fun theFormAsksForTheAddressThenShowsTheLinkToCopy() {
        var came by mutableStateOf<ClaimWrite<ClaimLink>?>(null)
        var email by mutableStateOf("")
        var copied: String? = null
        compose.setContent {
            InboxTheme { ClaimLinkForm("Finance", email, came, false, words, { email = it }, { asked += "make $email" }, { copied = it }) }
        }
        compose.onNodeWithTag("claim-link-make").assertIsNotEnabled()
        compose.onNodeWithTag("claim-link-email").performTextInput("carol@example.com")
        press("claim-link-make")
        assertEquals(listOf("make carol@example.com"), asked)
        came = ClaimWrite.Refused(409, "claimEmailIsGuest")
        compose.onNodeWithText("That address already belongs to a guest.").assertExists()
        came = ClaimWrite.Done(ClaimLink("https://acme.example/claim#code=abc", false))
        compose.onNodeWithText("https://acme.example/claim#code=abc").assertExists()
        compose.onNodeWithTag("claim-link-email").assertDoesNotExist()
        press("claim-link-copy")
        assertEquals("https://acme.example/claim#code=abc", copied)
    }

    @Test fun eachAnswerThatMadeNoLinkHasItsWords() {
        assertEquals("members.link.emailIsOwner", failureKey(ClaimWrite.Refused(409, "claimEmailIsOwner")))
        assertEquals("members.link.emailIsGuest", failureKey(ClaimWrite.Refused(409, "claimEmailIsGuest")))
        assertEquals("members.link.emailInvalid", failureKey(ClaimWrite.Refused(400, "invalid")))
        assertEquals("members.link.failed", failureKey(ClaimWrite.Refused(404, "notFound")))
        assertNull(failureKey(ClaimWrite.NotKnown))
    }

    @Test fun anAnswerThatIsHeldIsKeptOnItsClaimAndThePeopleAreReadAgain() {
        var reads = 0
        var changed = 0
        val claims = object : SeatClaims {
            override fun waiting(): ClaimsRead { reads++; return ClaimsRead.Ready(listOf(claim)) }
            override fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink> = ClaimWrite.NotKnown
            override fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation> {
                asked += "confirm $claim $pairingCode"
                return ClaimWrite.Done(Confirmation.HELD)
            }
            override fun reject(claim: String): ClaimWrite<Unit> = ClaimWrite.Done(Unit)
        }
        compose.setContent {
            InboxTheme {
                val state = rememberSeatClaims(Unit, claims, { changed++ }, Dispatchers.Unconfined)
                MembersPane(listOf(acme), emptyMap(), words, now = { now }, claims = state)
            }
        }
        compose.waitForIdle()
        press("claim-confirm-acme.audit")
        compose.waitForIdle()
        assertEquals(listOf("confirm acme.audit 3f2a-9c01-77be"), asked)
        compose.onNodeWithTag("claim-held-acme.audit").assertExists()
        assertEquals(1, changed)
        assertEquals(2, reads)
    }

    /** A node whose answers come out as `answer` says, counting how often the claims are read. */
    private class Answering(private val claim: WaitingClaim, private val answer: ClaimWrite<Confirmation>) : SeatClaims {
        var reads = 0
        override fun waiting(): ClaimsRead { reads++; return ClaimsRead.Ready(listOf(claim)) }
        override fun makeLink(org: String, seat: String, email: String): ClaimWrite<ClaimLink> = ClaimWrite.NotKnown
        override fun confirm(claim: String, pairingCode: String): ClaimWrite<Confirmation> = answer
        override fun reject(claim: String): ClaimWrite<Unit> = ClaimWrite.Done(Unit)
    }

    @Test fun anAnswerThatDidNotComeIsNotSaidAsAFailureAndTheNodeIsReadAgain() {
        val claims = Answering(claim, ClaimWrite.NotKnown)
        var changed = 0
        var state: SeatClaimsState? = null
        compose.setContent {
            InboxTheme {
                val read = rememberSeatClaims(Unit, claims, { changed++ }, Dispatchers.Unconfined)
                state = read
                MembersPane(listOf(acme), emptyMap(), words, now = { now }, claims = read)
            }
        }
        compose.waitForIdle()
        press("claim-confirm-acme.audit")
        compose.waitForIdle()
        compose.onNodeWithText("This could not be sent.").assertDoesNotExist()
        compose.onNodeWithTag("claim-confirm-acme.audit").assertIsEnabled()
        assertEquals(2, claims.reads)
        assertEquals(1, changed)
        compose.runOnIdle { runBlocking { state!!.makeLink("acme", "finance", "carol@example.com") } }
        compose.waitForIdle()
        assertEquals(3, claims.reads)
        assertEquals(2, changed)
    }

    @Test fun theAnswerThatItIsHeldIsLetGoOnceThePeopleAreReadAgain() {
        val claims = Answering(claim, ClaimWrite.Done(Confirmation.HELD))
        var people by mutableStateOf(acme)
        compose.setContent {
            InboxTheme {
                val state = rememberSeatClaims(Unit, claims, {}, Dispatchers.Unconfined, people)
                MembersPane(listOf(people), emptyMap(), words, now = { now }, claims = state)
            }
        }
        compose.waitForIdle()
        press("claim-confirm-acme.audit")
        compose.waitForIdle()
        compose.onNodeWithTag("claim-held-acme.audit").assertExists()
        // Read again, and the node lists no held change for this person: the confirmation was dropped.
        people = acme.copy(agents = null, externals = listOf(other))
        compose.waitForIdle()
        compose.onNodeWithTag("claim-held-acme.audit").assertDoesNotExist()
        compose.onNodeWithTag("claim-confirm-acme.audit").assertExists()
    }
}
