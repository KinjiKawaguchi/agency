package agency.android.app.held

import agency.android.app.enrollment.KeyScope
import agency.android.app.signing.SigningContext
import agency.android.client.held.HeldApprovalResult
import agency.android.client.held.HeldFields
import agency.android.client.held.HeldNames
import agency.android.client.held.approvalSentence
import agency.android.inbox.InboxWords
import agency.android.client.held.HeldTermsResult
import agency.android.client.node.Failure
import java.time.Instant
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test

/**
 * The approval of a held change, driven the way its screen drives it. Everything is a fake: the node, the prompt and the keys are in this file, and a "send" is a line in a list. An approval signs a
 * change of an org for good, so none of these tests may reach a node.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class HeldApprovalControllerTest {
    private val change = HeldChangeKey("acme", HeldTerms.HANDLE)

    private class Fixture(scope: TestScope) {
        var terms: HeldTermsResult = HeldTermsResult.Read(HeldTerms.json())
        var answer: HeldApprovalResult = HeldApprovalResult.Signed(3)
        var signing: suspend (HeldApprovalToSign) -> String = { "doc" }
        var current = true
        var context: SigningContext? = SigningContext(KeyScope("https://node.test", "alice"), "session", "acme", "approved-android", "KEY")
        val asked = mutableListOf<HeldChangeKey>()
        val sent = mutableListOf<Pair<HeldChangeKey, String>>()
        val signed = mutableListOf<HeldApprovalToSign>()
        val dispatcher = UnconfinedTestDispatcher(scope.testScheduler)
        val controller = HeldApprovalController(
            jobs = scope, io = dispatcher, terms = { asked += it; terms }, send = { key, document -> sent += key to document; answer },
            nodeTime = { Instant.parse("2026-12-17T12:00:00Z") }, sign = { toSign -> signed += toSign; signing(toSign) }, contextOf = { context },
            isCurrent = { current },
        )
    }

    private val said: (HeldFields) -> String? = { fields -> "Take off ${fields.kpi}/${fields.unit}" }

    @Test fun askingReadsTheTermsOnceAndConfirmsWithTheSentenceMadeFromTheLibrarysReadingAndSendsNothing() = runTest {
        val f = Fixture(this)
        f.controller.ask(change, "Acme", said)
        assertEquals(HeldApprovalState.Confirming(change, HeldTerms.json(), "Take off activation/app", "Acme"), f.controller.state)
        assertEquals(listOf(change), f.asked)
        assertTrue(f.sent.isEmpty() && f.signed.isEmpty())
    }

    @Test fun theKeyAChangeAddsIsHandedToTheWordsWithTheLibrarysPairingCodeAndItsCustody() = runTest {
        val f = Fixture(this)
        f.terms = HeldTermsResult.Read(HeldTerms.json(kind = "addDevice", extra = ""","label":"Pixel","device":"d-pixel","key":"${HeldTerms.ROOT}","keyCustody":"hardware""""))
        var seen: HeldFields? = null
        f.controller.ask(change, "Acme") { fields -> seen = fields; "Add device" }
        assertEquals(HeldTerms.ROOT, seen?.key)
        assertEquals("hardware", seen?.keyCustody)
        assertEquals(uniffi.agency_client_protocol.publicKeyDetails(HeldTerms.ROOT).pairingCode, seen?.keyCode)
        assertTrue(seen?.keyCode?.isNotBlank() == true)
    }

    @Test fun theConfirmationOfAKeyIsMadeFromTheTermsAndRefusedWithoutTheKeyNothingIsSignedOrSent() = runTest {
        val real: (HeldFields) -> String? = { fields -> approvalSentence(fields, HeldNames.NONE, InboxWords.forLanguage("ja").held) }
        val f = Fixture(this)
        f.terms = HeldTermsResult.Read(HeldTerms.json(kind = "addDevice", extra = ""","label":"Pixel","device":"d-pixel""""))
        f.controller.ask(change, "Acme", real)
        assertEquals("no key in the terms", HeldApprovalState.NothingSent(change), f.controller.state)
        f.controller.confirm()
        assertTrue(f.sent.isEmpty() && f.signed.isEmpty())
        f.terms = HeldTermsResult.Read(HeldTerms.json(kind = "addDevice", extra = ""","label":"Pixel","device":"d-pixel","key":"${HeldTerms.ROOT}","keyCustody":"hardware""""))
        f.controller.ask(change, "Acme", real)
        val code = uniffi.agency_client_protocol.publicKeyDetails(HeldTerms.ROOT).pairingCode
        assertEquals("alice のブラウザやアプリ「Pixel」の追加\n照合コード: $code\n鍵の保管場所: ハードウェア", (f.controller.state as HeldApprovalState.Confirming).sentence)
    }

    @Test fun termsThatCannotBeReadOrWordedAreNothingSentAndNothingIsSigned() = runTest {
        val broken = listOf(
            HeldTermsResult.Failed(Failure.UPDATE_NODE), HeldTermsResult.Refused(409, "approvals are off"), HeldTermsResult.Read("not json"), HeldTermsResult.Read("{}"),
            HeldTermsResult.Read(HeldTerms.json(org = "beta")), HeldTermsResult.Read(HeldTerms.json().replace(HeldTerms.HANDLE, "another-handle-of-the-node")),
            HeldTermsResult.Read(HeldTerms.json(kind = "future")),
        )
        for (answer in broken) {
            val f = Fixture(this).also { it.terms = answer }
            f.controller.ask(change, "Acme", said)
            assertEquals(answer.toString(), HeldApprovalState.NothingSent(change), f.controller.state)
            assertTrue(f.sent.isEmpty() && f.signed.isEmpty())
        }
        val f = Fixture(this)
        f.controller.ask(change, "Acme") { null }
        assertEquals(HeldApprovalState.NothingSent(change), f.controller.state)
    }

    @Test fun confirmingSignsTheTermsThatWereConfirmedWithTheNodesTimeAndAFreshOnceThenSendsExactlyOneDocument() = runTest {
        val f = Fixture(this)
        f.controller.ask(change, "Acme", said)
        f.controller.confirm()
        assertEquals(HeldApprovalState.Done(change, 3), f.controller.state)
        val toSign = f.signed.single()
        assertEquals(HeldTerms.json(), toSign.terms)
        assertEquals("2026-12-17T12:00:00Z", toSign.at)
        assertEquals("2026-12-17T12:05:00Z", toSign.ends)
        assertEquals("Acme", toSign.orgName)
        assertEquals("Take off activation/app", toSign.sentence)
        assertTrue(Regex("[0-9a-f]{32}").matches(toSign.once))
        assertEquals(listOf(change to "doc"), f.sent)
        f.controller.confirm()
        assertEquals("a second press sends nothing", 1, f.sent.size)
    }

    @Test fun eachApprovalDrawsItsOwnOnce() = runTest {
        val onces = (1..3).map {
            val f = Fixture(this)
            f.controller.ask(change, "Acme", said)
            f.controller.confirm()
            f.signed.single().once
        }
        assertEquals(3, onces.toSet().size)
    }

    @Test fun aCancelledPromptOrAKeyThatCannotSignIsNothingSentAndNothingGoesToTheNode() = runTest {
        for (failure in listOf<Exception>(HeldApprovalCancelled(), HeldApprovalUnavailable())) {
            val f = Fixture(this).also { it.signing = { throw failure } }
            f.controller.ask(change, "Acme", said)
            f.controller.confirm()
            assertEquals(HeldApprovalState.NothingSent(change), f.controller.state)
            assertTrue(f.sent.isEmpty())
        }
    }

    @Test fun noSigningContextForTheOrgIsNothingSentAndNothingIsSigned() = runTest {
        val f = Fixture(this).also { it.context = null }
        f.controller.ask(change, "Acme", said)
        f.controller.confirm()
        assertEquals(HeldApprovalState.NothingSent(change), f.controller.state)
        assertTrue(f.signed.isEmpty() && f.sent.isEmpty())
    }

    @Test fun eachAnswerOfTheNodeIsItsOwnState() = runTest {
        val answers = mapOf(
            HeldApprovalResult.Refused(401, "the approval does not hold") to HeldApprovalState.Refused(change, "the approval does not hold"),
            HeldApprovalResult.Refused(429, "") to HeldApprovalState.Refused(change, ""),
            HeldApprovalResult.Failed(Failure.NOT_ADMITTED) to HeldApprovalState.NothingSent(change),
            HeldApprovalResult.NotKnown to HeldApprovalState.NotKnown(change),
            HeldApprovalResult.Signed(9) to HeldApprovalState.Done(change, 9),
        )
        for ((answer, state) in answers) {
            val f = Fixture(this).also { it.answer = answer }
            f.controller.ask(change, "Acme", said)
            f.controller.confirm()
            assertEquals(state, f.controller.state)
            assertEquals("the document is sent once, whatever the answer", 1, f.sent.size)
        }
    }

    @Test fun cancellingTheConfirmationSendsNothingAndAnOldConnectionSetsNoState() = runTest {
        val f = Fixture(this)
        f.controller.ask(change, "Acme", said)
        f.controller.cancel()
        assertEquals(HeldApprovalState.Idle, f.controller.state)
        f.controller.confirm()
        assertTrue(f.signed.isEmpty() && f.sent.isEmpty())
        f.current = false
        f.controller.ask(change, "Acme", said)
        assertEquals("the connection ended: the answer sets nothing", HeldApprovalState.Reading(change), f.controller.state)
    }

    @Test fun aStateIsOfOneChangeAndDismissingEndsAFinishedOne() = runTest {
        val f = Fixture(this)
        f.controller.ask(change, "Acme", said)
        f.controller.confirm()
        val other = HeldChangeKey("acme", "another")
        assertEquals(HeldApprovalState.Idle, f.controller.state.of(other))
        assertEquals(f.controller.state, f.controller.state.of(change))
        assertTrue(f.controller.state.isFinished)
        f.controller.dismiss()
        assertEquals(HeldApprovalState.Idle, f.controller.state)
        assertFalse(f.controller.state.isFinished)
    }

    @Test fun whileTheTermsAreBeingReadNothingElseIsAsked() = runTest {
        val f = Fixture(this)
        f.current = false
        f.controller.ask(change, "Acme", said)
        f.controller.ask(change, "Acme", said)
        assertEquals("a second ask while reading reads nothing again", 1, f.asked.size)
    }
}
