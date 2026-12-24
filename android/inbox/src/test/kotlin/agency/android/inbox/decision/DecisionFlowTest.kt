package agency.android.inbox.decision

import agency.android.client.inbox.*
import agency.android.inbox.*
import agency.android.inbox.item.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class DecisionFlowTest {
    private val retryable = DecisionResult.Retryable(java.time.Instant.now())
    private val item = fixtureItem()
    private val draft = ItemDraft(item.key, "go", "  Keep my words\nexactly  ")
    private val scope = DecisionScope("https://node.example", item.accountId)
    private fun flow(confirm: Boolean = true) = DecisionFlow(scope, confirmBefore = confirm).open(item).edit(item, draft)
    private fun send() = flow(false).request(item, item.response(draft)!!, true)
    private fun changed(rich: JsonElement? = JsonPrimitive("malformed")) = item.copy(request = item.request.copy(explanation = rich))

    @Test fun confirmationHasNoSubmissionUntilConfirmedAndOptOutIsExplicit() {
        val step = flow().request(item, item.response(draft)!!, true)
        assertNull(step.attempt)
        assertTrue(step.state.recent.isEmpty())
        assertEquals(item.response(draft), step.state.confirmation!!.response)
        assertNull(step.state.copy(confirmation = null).confirm(item, true, true).attempt)
        val sent = step.state.confirm(item, true, true)
        assertFalse(sent.state.confirmBefore)
        assertNull(sent.state.selected)
        assertEquals(draft, sent.state.recent.single().draft)
        assertEquals("Keep my words\nexactly", sent.attempt!!.command.response.text)
        assertNull(sent.state.confirm(item, true, false).attempt)
        assertTrue(step.state.confirm(item, true, false).state.confirmBefore)
    }

    @Test fun changesHoldBothActionsPreserveDraftAndForceConfirmationEvenAfterOptOut() {
        for (newItem in listOf(changed(), item.copy(request = item.request.copy(context = "Changed context")),
            item.copy(request = item.request.copy(document = "Changed document")))) {
            val original = flow(false)
            val held = original.observe(newItem)
            assertTrue(held.held(newItem))
            assertEquals(draft, held.draft(newItem))
            for (response in listOf(newItem.response(draft)!!, newItem.response(draft, true)!!)) {
                assertNull(held.request(newItem, response, true).attempt)
                assertNull(held.request(newItem, response, true).state.confirmation)
                val acknowledged = held.acknowledge(newItem)
                val asked = acknowledged.request(newItem, response, true)
                assertNotNull(asked.state.confirmation)
                assertNull(asked.attempt)
                assertFalse(asked.state.watches.getValue(item.key).forceConfirmation)
                val sent = asked.state.confirm(newItem, true, false)
                assertNotNull(sent.attempt)
                assertFalse(sent.state.confirmBefore)
            }
        }
    }

    @Test fun disappearanceAndMalformedReplacementCountButAnUnchangedRefreshDoesNot() {
        val withRich = changed(buildJsonObject { put("summary", "first") })
        val state = DecisionFlow(scope).open(withRich).edit(withRich, draft)
        assertTrue(state.observe(item).held(item))
        val malformed = changed()
        assertTrue(state.observe(malformed).held(malformed))
        val refresh = withRich.copy(request = withRich.request.copy(thread = listOf(Post("lead", "Reply", "now"))))
        assertFalse(state.observe(refresh).held(refresh))
        assertFalse(state.acknowledge(withRich).watches.getValue(item.key).forceConfirmation)
    }

    @Test fun changedExplanationOrConfirmationDetailsInvalidateAnOpenConfirmation() {
        val asked = flow().request(item, item.response(draft)!!, true).state
        val changes = listOf(changed(), item.copy(request = item.request.copy(title = "Another title")),
            item.copy(request = item.request.copy(answerWith = AnswerWith("answer", "other"))),
            item.copy(request = item.request.copy(options = item.request.options.map { it.copy(text = "Different option") })))
        changes.forEach { replacement ->
            assertNull(asked.confirm(replacement, true, false).attempt)
            assertNull(asked.observe(replacement).confirmation)
        }
        val closed = asked.observe(changed()).acknowledge(changed())
        assertNull(closed.confirm(changed(), true, false).attempt)
        assertNotNull(closed.request(changed(), changed().response(draft)!!, true).state.confirmation)
    }

    @Test fun everySubmissionBoundaryRechecksReadinessOwnershipAndCurrentAction() {
        val response = item.response(draft)!!
        assertNull(flow(false).request(item, response, false).attempt)
        assertNull(flow().request(item, response, true).state.confirm(item, false, false).attempt)
        val invalid = listOf(item.copy(accountId = "other"), item.copy(isMine = false),
            item.copy(request = item.request.copy(waiting = "team")), item.copy(request = item.request.copy(kind = "future")),
            item.copy(request = item.request.copy(answerWith = AnswerWith("answer", "../bad"))),
            item.copy(request = item.request.copy(options = emptyList())))
        invalid.forEach { assertNull(flow(false).request(it, response, true).attempt) }
        assertNull(flow(false).request(item, response.copy(text = "Not the draft"), true).attempt)
        assertNull(flow(false).copy(selected = null).request(item, response, true).attempt)
        assertNull(send().state.request(item, response, true).attempt)
    }

    @Test fun retryKeepsCommandDiscardRestoresDraftAndOldCompletionsCannotChangeNewAttempts() {
        val sent = send()
        val attempt = sent.attempt!!
        assertEquals(DecisionPhase.PENDING, sent.state.recent.single().phase)
        assertEquals(sent.state, sent.state.discard(attempt.command.id))
        assertNull(sent.state.retry(attempt.command.id, true).attempt)
        val failed = sent.state.complete(attempt, retryable)
        assertNull(failed.retry(attempt.command.id, false).attempt)
        val retry = failed.retry(attempt.command.id, true)
        assertEquals(attempt.command, retry.attempt!!.command)
        assertEquals(2, retry.attempt.number)
        assertEquals(retry.state, retry.state.complete(attempt, DecisionResult.Accepted))
        val accepted = retry.state.complete(retry.attempt, DecisionResult.Accepted)
        assertEquals(DecisionPhase.ACCEPTED, accepted.recent.single().phase)
        assertEquals(accepted, accepted.complete(retry.attempt, retryable))
        val discarded = failed.discard(attempt.command.id)
        assertTrue(discarded.recent.isEmpty())
        assertEquals(draft, discarded.draft(item))
        assertEquals(discarded, discarded.complete(attempt, DecisionResult.Accepted))
        assertEquals(draft, discarded.open(item).draft(item))
    }

    @Test fun nodeAccountAndSessionChangesRejectOldResults() {
        val sent = send()
        for (otherScope in listOf(scope.copy(node = "https://other.example"), scope.copy(account = "other"), scope)) {
            val other = DecisionFlow(otherScope)
            assertEquals(other, other.complete(sent.attempt!!, DecisionResult.Accepted))
            assertTrue(other.drafts.isEmpty())
            assertTrue(other.recent.isEmpty())
        }
        for (wrong in listOf(sent.attempt!!.command.copy(scope = scope.copy(node = "other")),
            sent.attempt.command.copy(scope = scope.copy(account = "other")), sent.attempt.command.copy(session = "old"))) {
            assertEquals(sent.state, sent.state.complete(sent.attempt.copy(command = wrong), retryable))
        }
        val other = DecisionFlow(scope.copy(account = "other"))
        assertEquals(other, other.open(item).edit(item, draft).acknowledge(item))
    }

    @Test fun recentConditionsMatchWebAndFailuresRemainActionable() {
        val entry = send().state.recent.single()
        assertTrue(entry.matches(InboxConditions(query = "release")))
        assertTrue(entry.matches(InboxConditions(query = "Keep my words")))
        assertTrue(entry.matches(InboxConditions(places = setOf(item.key.org))))
        assertTrue(entry.matches(InboxConditions(places = setOf("${item.key.org}/${item.key.team}"))))
        for (conditions in listOf(InboxConditions(query = "missing"), InboxConditions(kind = InboxGroup.SIGNATURES),
            InboxConditions(authors = setOf(item.author)), InboxConditions(places = setOf("other")))) {
            assertFalse(entry.matches(conditions))
            assertTrue(entry.copy(result = retryable).matches(conditions))
        }
    }

    /** The owner's answer is in the thread, the author asked again, and the turn is the owner's once more. */
    private val back = item.copy(request = item.request.copy(thread = listOf(
        Post("owner", "Keep my words", "2026-12-01T10:00:00Z", by = item.accountId, choice = "go"),
        Post("lead", "One more question before it goes out.", "2026-12-02T09:00:00Z"))))

    @Test fun anAcceptedDecisionDoesNotBlockTheRequestThatComesBackToTheOwner() {
        val sent = send()
        val accepted = sent.state.complete(sent.attempt!!, DecisionResult.Accepted)
        // The node has not shown the answer yet: the request is still the one decided, and stays out of the way.
        assertEquals(accepted, accepted.open(item))
        // The node shows the answer and the author's new question: a new turn, which the owner can answer.
        val reopened = accepted.open(back)
        assertEquals(back.key, reopened.selected)
        val again = ItemDraft(back.key, "wait", "Not yet")
        val edited = reopened.edit(back, again)
        assertEquals(again, edited.draft(back))
        assertNotNull(edited.copy(confirmBefore = false).request(back, back.response(again)!!, true).attempt)
        assertEquals(DecisionPhase.ACCEPTED, edited.recent.single().phase)
    }

    @Test fun aDecisionThatIsStillUnsentKeepsItsRequestOutOfTheWayWhateverThreadComesBack() {
        val sent = send()
        for (state in listOf(sent.state, sent.state.complete(sent.attempt!!, retryable))) {
            assertEquals(state, state.open(back))
            assertNull(state.edit(back, ItemDraft(back.key, "wait", "x")).drafts[back.key]?.takeIf { it.text == "x" })
        }
    }

    @Test fun theListHidesAnAcceptedDecisionOnlyUntilTheNodeShowsTheRequestAgainWithANewPost() {
        val sent = send()
        val pending = sent.state.recent
        val accepted = sent.state.complete(sent.attempt!!, DecisionResult.Accepted).recent
        val failed = sent.state.complete(sent.attempt, retryable).recent
        for (entries in listOf(pending, accepted, failed)) assertTrue(entries.hides(item.key, item.request))
        assertTrue(pending.hides(back.key, back.request))
        assertTrue(failed.hides(back.key, back.request))
        assertFalse(accepted.hides(back.key, back.request))
        assertFalse(accepted.hides(RequestKey("acme", "app", "another"), item.request))
    }

    @Test fun theCommandCarriesTheNotesTheNodeKeepsInItsLogAsTheNodeGaveThemAndRetriesKeepThem() {
        val sent = send()
        assertEquals(DecisionNotes("Release the update?", "Release"), sent.attempt!!.command.notes)
        val retried = sent.state.complete(sent.attempt, retryable).retry(sent.attempt.command.id, true)
        assertEquals(sent.attempt.command.notes, retried.attempt!!.command.notes)
        val comment = flow(false).request(item, item.response(draft, commentOnly = true)!!, true)
        assertNull(comment.attempt!!.command.notes.choiceLabel)
        val long = item.copy(request = item.request.copy(title = "  Padded\u202E " + "\uD83D\uDE00".repeat(300) + "  "))
        val notes = DecisionFlow(scope, confirmBefore = false).open(long).edit(long, draft)
            .request(long, long.response(draft)!!, true).attempt!!.command.notes
        assertTrue(notes.title!!.startsWith("Padded\u202E "))
        assertEquals(200, notes.title!!.codePointCount(0, notes.title!!.length))
        val whitespace = item.copy(request = item.request.copy(title = "\u0085\u001Craw\u001F\u0085"))
        assertEquals("\u001Craw\u001F", whitespace.notes(item.response(draft)!!).title)
        val blank = item.copy(request = item.request.copy(title = "\u0085 "))
        assertNull(blank.notes(item.response(draft)!!).title)
        val paddedLimit = item.copy(request = item.request.copy(title = "\u0085" + "a".repeat(200)))
        assertEquals("a".repeat(200), paddedLimit.notes(item.response(draft)!!).title)
    }

    @Test fun aDecisionTextOverTheNodesLimitIsNotReady() {
        val at = ItemDraft(item.key, "go", "a".repeat(MAX_DECISION_TEXT))
        assertNotNull(item.response(at))
        assertNotNull(item.response(at, commentOnly = true))
        val over = at.copy(text = "a".repeat(MAX_DECISION_TEXT + 1))
        assertNull(item.response(over))
        assertNull(item.response(over, commentOnly = true))
        val emoji = at.copy(text = "\uD83D\uDE00".repeat(MAX_DECISION_TEXT))
        assertNotNull("characters, not UTF-16 units", item.response(emoji))
        assertNull(item.response(emoji.copy(text = emoji.text + "\uD83D\uDE00")))
    }

    @Test fun aCommentLeavesItsRequestListedAndItsWordsLeaveTheComposer() {
        val comment = flow(false).request(item, item.response(draft, commentOnly = true)!!, true).state
        assertFalse(comment.hasDecided(item))
        assertTrue(comment.drafts.isEmpty())
        assertTrue(send().state.hasDecided(item))
        val judged = item.copy(request = item.request.copy(answerWith = AnswerWith("judge", "p-1")))
        val words = ItemDraft(judged.key, text = "No, because of the dates")
        val judgement = DecisionFlow(scope, confirmBefore = false).open(judged).edit(judged, words)
            .request(judged, judged.response(words, commentOnly = true)!!, true).state
        assertTrue("a judgement in words is a judgement", judgement.hasDecided(judged))
        val open = item.copy(request = item.request.copy(options = emptyList(), kind = "question"))
        val answered = DecisionFlow(scope, confirmBefore = false).open(open).edit(open, ItemDraft(open.key, text = "Friday"))
            .request(open, open.response(ItemDraft(open.key, text = "Friday"))!!, true).state
        assertTrue("words are the answer of a request with no options", answered.hasDecided(open))
    }

    @Test fun aDiscardedCommentGoesInFrontOfWhatWasWrittenSince() {
        val sent = flow(false).request(item, item.response(draft, commentOnly = true)!!, true)
        val attempt = sent.attempt!!
        val failed = sent.state.complete(attempt, DecisionResult.Unexpected())
        assertEquals(draft, failed.discard(attempt.command.id).draft(item))
        val written = failed.open(item).edit(item, ItemDraft(item.key, "wait", "and more"))
        assertEquals(ItemDraft(item.key, "wait", "${draft.text}\n\nand more"), written.discard(attempt.command.id).draft(item))
    }
}
