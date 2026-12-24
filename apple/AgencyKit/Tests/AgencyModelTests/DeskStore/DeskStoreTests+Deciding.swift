@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// Drafts, and what a decision does on the device and on the pile.
extension DeskStoreTests {
    // MARK: Drafts

    @Test("drafts are kept as they change, and an empty one is dropped")
    func drafts() {
        let store = makeStore()
        store.setText("もう少し待って", for: first)
        store.toggleOption("a", for: first)
        #expect(store.draft(for: first) == DeskDraft(text: "もう少し待って", optionKey: "a"))
        #expect(storage.drafts[first] == DeskDraft(text: "もう少し待って", optionKey: "a"))
        store.toggleOption("a", for: first)
        #expect(store.draft(for: first).optionKey == nil)
        store.setText("", for: first)
        #expect(store.drafts.isEmpty)
        #expect(storage.drafts.isEmpty)
    }

    @Test("pressing the picked option again lets go of it, and the main button is off again as before anything was picked")
    func optionPressedAgain() throws {
        let store = makeStore()
        let question = try #require(Desk.openItems([Teams.team()]).first { $0.request.id == Teams.questionID })
        let option = try #require(question.request.options.first)
        let other = try #require(question.request.options.last)
        #expect(option.key != other.key)
        func canDecide() -> Bool {
            ReplyControls(item: question, draft: store.draft(for: question.id), isSending: false, isDeviceReady: true).canDecide
        }
        #expect(!canDecide())
        store.toggleOption(option.key, for: question.id)
        #expect(store.draft(for: question.id).optionKey == option.key && canDecide())
        store.toggleOption(other.key, for: question.id)
        #expect(store.draft(for: question.id).optionKey == other.key && canDecide(), "another option moves the pick")
        store.setText("もう少し待って", for: question.id)
        store.toggleOption(other.key, for: question.id)
        #expect(store.draft(for: question.id) == DeskDraft(text: "もう少し待って", optionKey: nil), "the words stay")
        #expect(!canDecide())
        store.toggleOption(other.key, for: question.id)
        #expect(canDecide(), "the option can be picked again")
    }

    @Test("drafts come back from the storage at the next launch")
    func draftsReload() {
        let kept = MemoryStorage([first: DeskDraft(text: "x", optionKey: "b")])
        #expect(makeStore(storage: kept).draft(for: first) == DeskDraft(text: "x", optionKey: "b"))
    }

    // MARK: Deciding

    @Test("a decision is signed as prepared, kept on the device, and the item leaves the pile and the count at once")
    func decide() async {
        let store = makeStore()
        await store.refresh()
        store.setText("条件つきで", for: first)
        submitter.hold()
        await store.send(.answer("条件つきで"), for: first)
        #expect(sender.sent.count == 1 && !sender.sent[0].isComment && sender.sent[0].text == "条件つきで" && sender.sent[0].answerWith.target == "r-1")
        #expect(store.draft(for: first).isEmpty && storage.drafts.isEmpty)
        #expect(kept.entries.map(\.itemID) == [first], "on the device before anything is sent")
        #expect(!store.items.map(\.id).contains(first), "off the pile")
        #expect(store.waitingCount == 1, "and off the count: the other one still waits")
        #expect(store.sending.isEmpty)
        submitter.release()
    }

    @Test("deciding does not wait for the node: the node never answers and the owner is on the next item")
    func doesNotWait() async {
        let store = makeStore()
        await store.refresh()
        submitter.hold()
        await store.send(.answer("go"), for: first)
        await waitUntil { submitter.isHolding }
        #expect(store.outbox.sending.count == 1, "it is being sent, in the background")
        #expect(store.items.map(\.id) == ["acme:app:r-2"] && store.sending.isEmpty)
        submitter.release()
    }

    @Test("once the node has taken it the entry is gone, and the desk is read again")
    func taken() async {
        let store = makeStore()
        await store.refresh()
        let readsBefore = source.meCalls
        await store.send(.answer("yes"), for: first)
        await store.outbox.flush()
        #expect(store.outbox.entries.isEmpty && kept.entries.isEmpty)
        #expect(submitter.sent.map(\.envelope.id) == ["env-1"])
        #expect(source.meCalls == readsBefore + 1)
    }

    @Test("a decision the node took stays off the pile and the count until the desk has been read again: the request does not flash back")
    func takenStaysOffUntilRead() async {
        let store = makeStore()
        await store.refresh()
        source.holdNextMe()
        await store.send(.answer("yes"), for: first)
        await waitUntil { source.isHolding }
        #expect(store.outbox.entries.isEmpty, "the node took it, and the desk is being read again")
        #expect(!store.items.map(\.id).contains(first) && store.waitingCount == 1)
        source.release()
        await waitUntil { store.outbox.justTaken.isEmpty }
        #expect(store.outbox.justTaken.isEmpty, "and it is let go of once the desk has been read")
    }

    @Test("a decided item does not come back on the pile while its send is pending or refused, though the node's view still lists it, and comes back when discarded")
    func staysOff() async {
        let store = makeStore()
        await store.refresh()
        submitter.set(failure: NodeError.http(status: 409, message: "refused: not yours"))
        await store.send(.answer("hm"), for: first)
        await store.outbox.flush()
        await store.refresh()
        #expect(!store.items.map(\.id).contains(first), "refused for good: it waits for the owner to let go")
        #expect(store.outbox.failed.first?.failure?.reason == "refused: not yours")
        let id = store.outbox.entries[0].id
        store.discardDecision(id)
        #expect(store.items.map(\.id).contains(first) && store.waitingCount == 2)
        #expect(store.draft(for: first) == DeskDraft(text: "hm", optionKey: nil), "what was typed is back in the draft")
    }

    @Test("a refused comment that is discarded goes in front of what was written since, and the option picked since stays")
    func discardedCommentKeepsTheNewDraft() async {
        let store = makeStore()
        await store.refresh()
        submitter.set(failure: NodeError.http(status: 409, message: "refused: not yours"))
        await store.send(.answer("the first comment"), for: first)
        await store.outbox.flush()
        store.setText("written since", for: first)
        store.toggleOption("a", for: first)
        store.discardDecision(store.outbox.entries[0].id)
        #expect(store.draft(for: first) == DeskDraft(text: "the first comment\n\nwritten since", optionKey: "a"))
    }

    @Test("words given back keep a page's place only where it is true of all of them")
    func placeOfBothWords() {
        let costs = PagePlace(id: "costs", heading: "What it costs")
        let dates = PagePlace(id: "dates", heading: "Dates")
        let kept = DeskDraft(text: "old", place: costs)
        #expect(kept.keeping(DeskDraft(text: "new", place: costs)) == DeskDraft(text: "old\n\nnew", place: costs))
        #expect(kept.keeping(DeskDraft(text: "new", place: dates)) == DeskDraft(text: "old\n\nnew"))
        #expect(kept.keeping(DeskDraft(text: "new")) == DeskDraft(text: "old\n\nnew"))
        #expect(DeskDraft(text: "old").keeping(DeskDraft(text: "new", place: dates)) == DeskDraft(text: "old\n\nnew"))
        #expect(kept.keeping(DeskDraft(text: " ", place: dates)) == DeskDraft(text: "old", place: dates))
        #expect(DeskDraft(text: "", place: costs).keeping(DeskDraft(text: "new", place: dates)) == DeskDraft(text: "new", place: dates))
    }

    @Test("a comment about a place of the page that is discarded comes back as its words and its place")
    func discardedPlaceComesBack() async {
        let store = makeStore()
        await store.refresh()
        submitter.set(failure: NodeError.http(status: 409, message: "refused: not yours"))
        let draft = DeskDraft(text: "hm", place: PagePlace(id: "costs", heading: "What it costs"))
        await store.send(.answer(draft.sentText), for: first)
        await store.outbox.flush()
        store.discardDecision(store.outbox.entries[0].id)
        #expect(store.draft(for: first) == draft)
    }

    @Test("a priority that the node refused and the owner lets go of gives the desk no draft back: it is no request of the pile")
    func discardedPriorityLeavesNoDraft() throws {
        let store = makeStore()
        let envelope = DecisionEnvelope(
            id: String(repeating: "b", count: 32), kind: .prioritize, org: "acme", team: "app", target: "app#12", text: "", choice: "low",
            account: "alice", at: "2026-11-24T12:00:00Z"
        )
        var entry = PendingDecision(
            itemID: PendingDecision.priorityItemID(org: "acme", team: "app", target: "app#12"),
            signed: SignedDecision(envelope: envelope, signer: "d-0123456789ab", signature: "AAAA", title: "t", choiceLabel: "低"),
            isComment: false, createdAt: Date(timeIntervalSince1970: 0)
        )
        entry.failedForTest(PendingDecision.Failure(reason: "refused", isFinal: true, status: 403))
        try store.outbox.keep(entry)
        store.discardDecision(entry.id)
        #expect(store.outbox.entries.isEmpty)
        #expect(store.draft(for: entry.itemID) == DeskDraft(), "nothing is kept under the priority's key")
    }

    @Test("a new task that the node refused and the owner lets go of gives the desk no draft back: it answers no request of the pile")
    func discardedNewTaskLeavesNoDraft() throws {
        let store = makeStore()
        let envelope = DecisionEnvelope(
            id: String(repeating: "c", count: 32), kind: .createTicket, org: "acme", team: "app", target: "app#1", text: "Fix the link", choice: "high",
            account: "alice", at: "2026-11-24T12:00:00Z"
        )
        var entry = PendingDecision(
            itemID: PendingDecision.newTicketItemID(org: "acme", team: "app", id: envelope.id),
            signed: SignedDecision(envelope: envelope, signer: "d-0123456789ab", signature: "AAAA", title: "Fix the link", choiceLabel: "高"),
            isComment: false, createdAt: Date(timeIntervalSince1970: 0)
        )
        entry.failedForTest(PendingDecision.Failure(reason: "refused", isFinal: true, status: 403))
        try store.outbox.keep(entry)
        store.discardDecision(entry.id)
        #expect(store.outbox.entries.isEmpty)
        #expect(store.draft(for: entry.itemID) == DeskDraft(), "nothing is kept under the new task's key")
    }

    private func log(_ state: String, target: String = "r-1") -> DecisionLog {
        let json = """
        {"entries":[{"choice":"a","decidedAt":"2026-11-27T10:00:00Z","id":"env-1","kind":"answer","org":"acme","state":\(state),
        "target":"\(target)","team":"app","text":""}]}
        """
        return try! JSONDecoder().decode(DecisionLog.self, from: Data(json.utf8))
    }

    @Test("a decision the node took stays off the pile and the count while the decision log says it is queued, though the node's view still lists the request")
    func queuedStaysOff() async {
        let store = makeStore()
        await store.send(.answer("yes"), for: first)
        await store.refresh()
        source.set(decisions: .success(log(#"{"kind":"queued","attempts":1,"nextAt":"2026-11-27T10:00:15Z"}"#)))
        await store.outbox.flush()
        await store.refresh()
        #expect(store.outbox.entries.isEmpty, "the node took it")
        #expect(!store.items.map(\.id).contains(first) && store.waitingCount == 1, "not back before the team has applied it")
        source.set(decisions: .success(log(#"{"kind":"applied"}"#)))
        await store.refresh()
        #expect(store.items.map(\.id).contains(first), "the node's own view decides once the log no longer says queued")
    }

    @Test("a decision the team's node refused later is back on the pile")
    func refusedLaterIsBack() async {
        let store = makeStore()
        await store.refresh()
        await store.send(.answer("yes"), for: first)
        await store.outbox.flush()
        source.set(decisions: .success(log(#"{"kind":"refused","message":"not yours"}"#)))
        await store.refresh()
        #expect(store.items.map(\.id).contains(first))
    }

    @Test("a comment on a request with options is kept as a comment: no choice, and nothing decided")
    func decideComment() async {
        source.set { _, _ in Teams.snapshot() }
        let store = makeStore()
        await store.refresh()
        let question = "acme:app:" + Teams.questionID
        await store.send(.comment("来週にしてください"), for: question)
        #expect(sender.sent.count == 1 && sender.sent[0].isComment && sender.sent[0].choice == nil)
        #expect(store.outbox.entries.first?.isComment == true)
    }

    @Test("a comment leaves its request on the pile and in the count, shows as a post at once, and a decision after it is still kept; a decision takes the request off")
    func commentKeepsOpen() async {
        source.set { _, _ in Teams.snapshot() }
        let store = makeStore()
        await store.refresh()
        let question = "acme:app:" + Teams.questionID
        let waiting = store.waitingCount
        submitter.hold()
        await store.send(.comment("来週にしてください"), for: question)
        #expect(store.items.map(\.id).contains(question), "a comment decides nothing")
        #expect(store.waitingCount == waiting)
        #expect(store.pendingComments(for: question).map(\.text) == ["来週にしてください"])
        #expect(store.pendingComments(for: first).isEmpty)
        await store.send(.choose(optionKey: "a", note: ""), for: question)
        #expect(!store.items.map(\.id).contains(question), "a decision after the comment takes it off")
        #expect(store.outbox.entries.count == 2)
        submitter.release()
    }

    /// A queued entry with no choice, as the log has it for a comment and for the answer to a request with no options alike.
    private func queuedWithNoChoice(target: String = "r-1") -> DecisionLog {
        let json = """
        {"entries":[{"decidedAt":"2026-11-27T10:00:00Z","id":"env-9","kind":"answer","org":"acme","state":{"kind":"queued","attempts":0,"nextAt":"2026-11-27T10:05:00Z"},
        "target":"\(target)","team":"app","text":"wait"}]}
        """
        return try! JSONDecoder().decode(DecisionLog.self, from: Data(json.utf8))
    }

    /// The fixture's first request, with two options.
    private func giveFirstRequestOptions() {
        source.set(snapshot: { _, _ in
            var object = try Fixture.object("team-snapshot-local")
            var view = object["view"] as! [String: Any]
            var requests = view["requests"] as! [[String: Any]]
            requests[0]["options"] = [["key": "a", "text": "高", "isRecommended": false], ["key": "b", "text": "低", "isRecommended": false]]
            view["requests"] = requests
            object["view"] = view
            return try JSONDecoder().decode(TeamSnapshot.self, from: JSONSerialization.data(withJSONObject: object))
        })
    }

    @Test("a queued answer to a request with no options keeps it off the pile and the count, though the log shows it with no choice as it shows a comment")
    func queuedAnswerWithNoOptionsStaysOff() async {
        let store = makeStore()
        source.set(decisions: .success(queuedWithNoChoice()))
        await store.refresh()
        #expect(!store.items.map(\.id).contains(first))
        #expect(store.waitingCount == 1, "r-2 still waits, r-1 does not come back")
    }

    @Test("a comment the decision log holds as queued on a request with options does not keep it off the pile: only a decision does")
    func queuedCommentDoesNotHide() async {
        let store = makeStore()
        giveFirstRequestOptions()
        source.set(decisions: .success(queuedWithNoChoice()))
        await store.refresh()
        #expect(store.items.map(\.id).contains(first))
        #expect(store.waitingCount == 2)
    }

    @Test("a decision that cannot be signed keeps the draft and says why; editing clears the message")
    func signFails() async {
        let store = makeStore()
        await store.refresh()
        store.setText("keep me", for: first)
        sender.set(failure: NodeError.http(status: 403, message: "writes are for the owner"))
        await store.send(.answer("keep me"), for: first)
        #expect(store.sendFailures[first] == "writes are for the owner")
        #expect(store.draft(for: first).text == "keep me")
        #expect(store.outbox.entries.isEmpty && store.items.map(\.id).contains(first))
        #expect(store.sending.isEmpty)
        store.setText("keep me!", for: first)
        #expect(store.sendFailures[first] == nil)
    }

    @Test("a cancelled confirmation says nothing and keeps the draft; a locked Face ID says what to do")
    func signCancelledOrLocked() async {
        let store = makeStore()
        await store.refresh()
        store.setText("keep me", for: first)
        sender.set(failure: SigningFailure.cancelled)
        await store.send(.answer("keep me"), for: first)
        #expect(store.sendFailures[first] == nil && store.draft(for: first).text == "keep me" && store.outbox.entries.isEmpty && store.sending.isEmpty)
        sender.set(failure: SigningFailure.biometryLocked(.touchID, .iPhone))
        await store.send(.answer("keep me"), for: first)
        #expect(store.sendFailures[first] == Ja.Failure.biometryLocked(biometry: "Touch ID", device: "iPhone") && store.draft(for: first).text == "keep me")
    }

    @Test("a decision that cannot be written to the device is not accepted: the draft stays and the item stays")
    func notKept() async {
        let store = makeStore()
        await store.refresh()
        store.setText("x", for: first)
        kept.failsToWrite = true
        await store.send(.answer("x"), for: first)
        #expect(store.sendFailures[first] == Ja.Outbox.notKept && store.draft(for: first).text == "x")
        #expect(store.outbox.entries.isEmpty && store.items.map(\.id).contains(first) && submitter.sent.isEmpty)
    }

    @Test("a decision that finds the session over asks for a new sign-in and keeps the draft")
    func signSessionEnded() async {
        let store = makeStore()
        await store.refresh()
        store.setText("x", for: first)
        sender.set(failure: NodeError.sessionExpired)
        await store.send(.answer("x"), for: first)
        #expect(store.needsSignIn)
        #expect(store.draft(for: first).text == "x")
        #expect(store.sendFailures[first] == Ja.Outbox.signInEndedUnsent, "nothing was signed or kept, so it promises no send: the owner decides again")
        #expect(store.outbox.entries.isEmpty, "nothing is kept to be sent after the sign-in")
    }

    @Test("a reply the request does not allow is refused before anything is signed")
    func refusedBeforeSigning() async {
        let store = makeStore()
        await store.refresh()
        await store.send(.comment("words"), for: first)
        #expect(sender.sent.isEmpty)
        #expect(store.sendFailures[first] != nil)
        await store.send(.comment("x"), for: "acme:app:unknown")
        #expect(sender.sent.isEmpty)
    }

    @Test("while a decision is being signed, the same item is not decided again")
    func noDoubleDecision() async {
        let store = makeStore()
        await store.refresh()
        sender.holdNextSend()
        let running = Task { await store.send(.answer("once"), for: first) }
        await waitUntil { sender.isHolding }
        #expect(store.sending == [first])
        await store.send(.answer("twice"), for: first)
        sender.release()
        await running.value
        #expect(sender.sent.count == 1 && sender.sent[0].text == "once")
    }

    @Test("an item that was already decided is not decided again")
    func noRedecision() async {
        let store = makeStore()
        await store.refresh()
        await store.send(.answer("one"), for: first)
        await store.send(.answer("two"), for: first)
        #expect(sender.sent.count == 1)
    }
}
