import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

@Suite("What was decided lately")
struct DecidedRowsTests {
    private let base = Date(timeIntervalSince1970: 1_800_000_000)

    private func pending(_ number: Int, title: String? = "Pay the invoice?", choice: String? = "Approve", isComment: Bool = false) -> PendingDecision {
        let envelope = DecisionEnvelope(
            id: "id-\(number)", kind: .answer, org: "acme", team: "app", target: "r-\(number)", text: isComment ? "A word." : "ok", choice: isComment ? nil : "a",
            account: "alice", at: "2026-11-27T10:00:00Z"
        )
        return PendingDecision(
            itemID: "acme:app:r-\(number)", signed: SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: title, choiceLabel: isComment ? nil : choice),
            isComment: isComment, createdAt: base.addingTimeInterval(TimeInterval(number) * 60)
        )
    }

    private func entry(_ id: String, state: String, at: String = "2026-11-27T10:30:00Z") throws -> DecisionEntry {
        try JSONDecoder().decode(DecisionEntry.self, from: Data("""
        {"id":"\(id)","org":"acme","team":"app","kind":"answer","target":"r-x","title":"Ship it?","text":"","choice":"a","choiceLabel":"Yes",
         "decidedAt":"\(at)","state":\(state)}
        """.utf8))
    }

    @Test("a decision kept on the device is a row at once, and says what was chosen and nothing of how far it has got")
    func made() throws {
        let row = try #require(DecidedRows.rows(pending: [pending(1)], recent: []).first)
        #expect(row.id == "id-1" && row.title == "Pay the invoice?" && row.line == "「Approve」を選びました。" && row.outcome == .made && !row.isFailed)
        let comment = try #require(DecidedRows.rows(pending: [pending(2, isComment: true)], recent: []).first)
        #expect(comment.line == "コメントしました。")
    }

    private func failedAndMade() -> [DecidedRow] {
        var failed = pending(1, title: "Pay the invoice?")
        failed.failedForTest(.init(reason: "HTTP 503", isFinal: false))
        return DecidedRows.rows(pending: [failed, pending(2, title: "Ship it?")], recent: [])
    }

    @Test("a decision that did not get through is left by every kind, word, place and drafter, and the others are narrowed as before")
    func failedIsNeverHidden() {
        let rows = failedAndMade()
        #expect(DecidedRows.shown(rows, filter: .all, query: InboxQuery()).map(\.id) == ["id-2", "id-1"])
        #expect(DecidedRows.shown(rows, filter: .group("request"), query: InboxQuery()).map(\.id) == ["id-1"], "a kind takes the others off, and not this one")
        #expect(DecidedRows.shown(rows, filter: .all, query: InboxQuery(text: "nothing like it")).map(\.id) == ["id-1"], "words")
        #expect(DecidedRows.shown(rows, filter: .all, query: InboxQuery(drafters: ["Lead"])).map(\.id) == ["id-1"], "a drafter takes every row off, this one too is left")
        #expect(DecidedRows.shown(rows, filter: .all, query: InboxQuery(text: "ship")).map(\.id) == ["id-2", "id-1"], "a match is shown beside it")
    }

    @Test("a folded group still draws the rows that did not get through")
    func foldedKeepsFailed() {
        let rows = failedAndMade()
        #expect(DecidedRows.visible(rows, isFolded: false).map(\.id) == ["id-2", "id-1"])
        #expect(DecidedRows.visible(rows, isFolded: true).map(\.id) == ["id-1"])
        #expect(DecidedRows.visible(rows.filter { !$0.isFailed }, isFolded: true).isEmpty)
    }

    @Test("the group is shown for a failed decision with a kind chosen, and the inbox does not say there is nothing")
    func failedShowsTheGroup() {
        let kind = InboxList(items: [], filter: .group("request"))
        #expect(kind.presentation(decidedCount: 1, hasFailedDecision: true, hasDecidedFailure: false) == .init(showsDecided: true, isNothing: false))
        #expect(kind.presentation(decidedCount: 1, hasFailedDecision: false, hasDecidedFailure: false).showsDecided == false)
    }

    @Test("one that did not get through says so; it can be sent again while that may help, and a refusal for good can only be discarded")
    func failed() throws {
        var waiting = pending(1)
        waiting.failedForTest(.init(reason: "HTTP 503", isFinal: false))
        var refused = pending(2)
        refused.failedForTest(.init(reason: "the org does not have this device", isFinal: true))
        let rows = DecidedRows.rows(pending: [waiting, refused], recent: [])
        let byID = Dictionary(uniqueKeysWithValues: rows.map { ($0.id, $0) })
        #expect(byID["id-1"]?.outcome == .failed(reason: "HTTP 503", canSendAgain: true, canDiscard: false), "it will be tried again by itself, and may be taken any moment: no discard")
        #expect(byID["id-2"]?.outcome == .failed(reason: "the org does not have this device", canSendAgain: false, canDiscard: true), "the node received it and refused it: sending it again is refused again")
        #expect(rows.allSatisfy { $0.isFailed })
    }

    @Test("a row sent again by itself says when the next try is, and a refused one or one the node refused says nothing of waiting")
    func waitingLine() throws {
        var waiting = pending(1)
        waiting.recordFailure(reason: "HTTP 503", isFinal: false, retryAt: base.addingTimeInterval(300))
        var soon = pending(2)
        soon.recordFailure(reason: "HTTP 503", isFinal: false, retryAt: nil)
        var refused = pending(3)
        refused.failedForTest(.init(reason: "not yours to decide", isFinal: true))
        let logged = try entry("n-4", state: #"{"kind":"refused","message":"not yours to decide"}"#)
        let rows = DecidedRows.rows(pending: [waiting, soon, refused], recent: [logged])
        let byID = Dictionary(uniqueKeysWithValues: rows.map { ($0.id, $0) })
        #expect(byID["id-1"]?.waitingLine(at: base) == Ja.Talk.Kept.retrying(nextInSeconds: 300))
        #expect(byID["id-1"]?.waitingLine(at: base)?.contains("5 分後") == true)
        #expect(byID["id-2"]?.waitingLine(at: base) == "まだ送れていません。まもなく再送します。")
        #expect(byID["id-3"]?.waitingLine(at: base) == nil, "refused for good: nothing is waiting")
        #expect(byID["n-4"]?.waitingLine(at: base) == nil, "refused by the team's node: nothing is waiting")
        #expect(DecidedRows.rows(pending: [pending(5)], recent: []).first?.waitingLine(at: base) == nil)
        #expect(!(byID["id-1"]?.waitingLine(at: base)?.contains("破棄") ?? true), "it names no button the row has not got")
    }

    // MARK: What each state says, in the web's words (#1431)

    private func rows(_ entries: [PendingDecision], recent: [DecisionEntry] = []) -> [DecidedRow] { DecidedRows.rows(pending: entries, recent: recent) }

    @Test("a refused entry with no option picked says that discarding gives back the words, not that its request comes back to the list")
    func discardNoteOfWords() throws {
        var words = pending(3, choice: nil, isComment: true)
        words.failedForTest(PendingDecision.Failure(reason: "not yours to decide", isFinal: true, status: 409))
        let row = try #require(rows([words]).first)
        #expect(row.details(at: base, pause: DecidedPause(isSignInEnded: false, rows: [])).last == (try said("decided.discardWordsNote")))
    }
    private func said(_ key: String, _ args: String...) throws -> DecidedRow.Detail { .said(try #require(try WebWords.inbox().text(key, args))) }

    @Test("a decision that will be tried again says when, and the reason of the last try stays a bare line with no label and no count of tries")
    func retrying() throws {
        var soon = pending(1)
        soon.recordFailure(reason: "HTTP 503", isFinal: false, retryAt: base.addingTimeInterval(300))
        var now = pending(2)
        now.recordFailure(reason: "timeout", isFinal: false, retryAt: nil)
        let none = DecidedPause(isSignInEnded: false, rows: [])
        let byID = Dictionary(uniqueKeysWithValues: rows([soon, now]).map { ($0.id, $0) })
        #expect(byID["id-1"]?.details(at: base, pause: none) == [try said("decided.retryingAt", "5 分後"), .reason("HTTP 503")])
        #expect(byID["id-2"]?.details(at: base, pause: none) == [try said("decided.retryingNow"), .reason("timeout")])
    }

    @Test("a decision the node refused says so, the reason as given and what discarding does, and has no button but the discard")
    func refusedByTheHomeNode() throws {
        var refused = pending(1)
        refused.failedForTest(.init(reason: "not yours to decide", isFinal: true))
        let row = try #require(rows([refused]).first)
        #expect(row.details(at: base, pause: DecidedPause(isSignInEnded: false, rows: [])) == [try said("decided.refusedLead"), .reason("not yours to decide"), try said("decided.discardNote")])
        #expect(row.outcome == .failed(reason: "not yours to decide", canSendAgain: false, canDiscard: true))
        #expect(Ja.InboxItem.decidedFailed == (try WebWords.inbox().text("decided.failed")), "the tag")
    }

    @Test("a refusal the team's node made later is told in the desk's words, with the node's reason, and offers nothing")
    func refusedLater() throws {
        let logged = try entry("n-1", state: #"{"kind":"refused","message":"not yours to decide"}"#)
        let row = try #require(rows([], recent: [logged]).first)
        let web = try #require(try WebWords.named("desk").text("recent.refusedDetail", "not yours to decide"))
        #expect(row.details(at: base, pause: DecidedPause(isSignInEnded: false, rows: [])) == [.said(web)])
        #expect(row.outcome == .failed(reason: "not yours to decide", canSendAgain: false, canDiscard: false))
    }

    @Test("a decision that stopped for its age says that and what discarding does, with no reason and no refusal, and has only the discard")
    func expired() throws {
        var old = pending(1)
        old.stopForAge()
        let row = try #require(rows([old]).first)
        let none = DecidedPause(isSignInEnded: false, rows: [])
        #expect(row.details(at: base, pause: none) == [try said("decided.expired"), try said("decided.discardNote")])
        #expect(row.outcome == .failed(reason: nil, canSendAgain: false, canDiscard: true) && row.isExpired)
        let paused = DecidedPause(isSignInEnded: true, rows: [row])
        #expect(!row.isWaitingForSignIn(paused) && paused.place == .none, "it waits for nothing: the owner is the one who acts")
    }

    @Test("a refusal of the node's is not told as an expired one")
    func refusalIsNotExpired() throws {
        var refused = pending(1)
        refused.failedForTest(.init(reason: "not yours to decide", isFinal: true))
        let row = try #require(rows([refused]).first)
        let lead = try said("decided.refusedLead")
        #expect(!row.isExpired && row.details(at: base, pause: DecidedPause(isSignInEnded: false, rows: [])).first == lead)
    }

    @Test("with the sign-in gone, one decision that waits says why on its own row, with no time, and the group says nothing at its head")
    func pausedAlone() throws {
        var retry = pending(1)
        retry.recordFailure(reason: "HTTP 503", isFinal: false, retryAt: base.addingTimeInterval(300))
        let list = rows([retry], recent: [try entry("n-2", state: #"{"kind":"applied"}"#)])
        let pause = DecidedPause(isSignInEnded: true, rows: list)
        #expect(pause.place == .row && pause.headLine == nil)
        let kept = try #require(list.first { $0.id == "id-1" })
        #expect(kept.details(at: base, pause: pause) == [try said("decided.signInEnded")], "no time and no reason of an old try")
        #expect(list.first { $0.id == "n-2" }?.details(at: base, pause: pause) == [], "a decision of the node's list is not waiting for anything")
    }

    @Test("with the sign-in gone, several that wait are told once at the head, and their rows say nothing of time or of waiting")
    func pausedTogether() throws {
        var retry = pending(2)
        retry.recordFailure(reason: "HTTP 503", isFinal: false, retryAt: nil)
        let list = rows([pending(1), retry])
        let pause = DecidedPause(isSignInEnded: true, rows: list)
        #expect(pause.place == .head)
        #expect(pause.headLine == (try WebWords.inbox().text("decided.signInEnded")))
        #expect(list.allSatisfy { $0.details(at: base, pause: pause).isEmpty })
        #expect(list.allSatisfy { $0.isWaitingForSignIn(pause) })
    }

    @Test("a decision the node refused for good does not wait for the sign-in: it says what it says, and is not counted for the sentence")
    func pausedWithARefusal() throws {
        var refused = pending(1)
        refused.failedForTest(.init(reason: "not yours to decide", isFinal: true))
        let list = rows([refused, pending(2)])
        let pause = DecidedPause(isSignInEnded: true, rows: list)
        #expect(pause.place == .row, "one waits, one does not")
        #expect(list.first { $0.id == "id-1" }?.details(at: base, pause: pause) == [try said("decided.refusedLead"), .reason("not yours to decide"), try said("decided.discardNote")])
        #expect(list.first { $0.id == "id-2" }?.details(at: base, pause: pause) == [try said("decided.signInEnded")])
    }

    @Test("when the sign-in is not gone nothing is said of it, whatever is kept")
    func notPaused() {
        let list = rows([pending(1), pending(2)])
        let pause = DecidedPause(isSignInEnded: false, rows: list)
        #expect(pause.place == .none && pause.headLine == nil)
        #expect(list.allSatisfy { !$0.isWaitingForSignIn(pause) && $0.details(at: base, pause: pause).isEmpty })
    }

    @Test("the node's list adds the decisions that are not kept here, and what it holds or has taken says nothing, while a refusal is a row that did not get through")
    func fromTheNode() throws {
        let queued = try entry("n-1", state: #"{"kind":"queued","attempts":2,"nextAt":"2026-11-27T10:40:00Z","lastError":"timeout"}"#)
        let applied = try entry("n-2", state: #"{"kind":"applied"}"#)
        let delivered = try entry("n-3", state: #"{"kind":"delivered"}"#)
        let refused = try entry("n-4", state: #"{"kind":"refused","message":"not yours to decide"}"#)
        let rows = DecidedRows.rows(pending: [], recent: [queued, applied, delivered, refused])
        #expect(rows.map(\.outcome) == [.made, .made, .made, .failed(reason: "not yours to decide", canSendAgain: false, canDiscard: false)])
        #expect(rows.allSatisfy { $0.line == "「Yes」を選びました。" })
    }

    @Test("a decision that is both kept here and in the node's list is one row, the kept one, and the newest are first")
    func once() throws {
        let both = try entry("id-1", state: #"{"kind":"applied"}"#, at: "2030-01-01T00:00:00Z")
        let older = try entry("n-9", state: #"{"kind":"applied"}"#, at: "2001-01-01T00:00:00Z")
        let rows = DecidedRows.rows(pending: [pending(1), pending(2)], recent: [older, both])
        #expect(rows.map(\.id) == ["id-2", "id-1", "n-9"])
    }

    @Test("the same words and places narrow the rows, and no drafter, which a decision has none")
    func narrowed() throws {
        let row = try #require(DecidedRows.rows(pending: [pending(1)], recent: []).first)
        #expect(InboxQuery().matches(row) && InboxQuery(text: "INVOICE").matches(row) && InboxQuery(text: "approve").matches(row))
        #expect(!InboxQuery(text: "nothing like this").matches(row))
        #expect(InboxQuery(places: [InboxPlace(org: "acme")]).matches(row) && !InboxQuery(places: [InboxPlace(org: "harbor")]).matches(row))
        #expect(!InboxQuery(drafters: ["Lead"]).matches(row))
    }
}
