import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// A reason the node gives that the app puts inside a sentence, or on a row of a decision that did not get through, is one line: a line break of the node's is `?`, as in every label.
@Suite("Reasons are drawn on one line")
struct OneLineReasonsTests {
    private let now = Date(timeIntervalSince1970: 1_800_000_000)
    private let reason = "First line\nSecond line"
    private let oneLine = "First line?Second line"

    @Test("a copy that could not be renewed, or never read, says its reason on one line, in the desk's words and the overview's")
    func replica() {
        #expect(Ja.Desk.staleCopy(when: "2 時間前", reason: reason).contains(oneLine) && !Ja.Desk.staleCopy(when: "2 時間前", reason: reason).contains("\n"))
        #expect(Ja.Desk.neverRead(reason: reason) == "このチームのノードはまだ読めていません: \(oneLine)")
        #expect(Ja.Overview.staleFrom("2 時間前", reason: reason).hasSuffix(oneLine) && Ja.Overview.neverRead(reason: reason) == "まだ読めていません: \(oneLine)")
        let source: [String: Any] = ["kind": "replica", "fetchedAt": "2026-11-24T10:00:00Z", "triedAt": "2026-11-24T12:00:00Z", "error": reason]
        let text = ReplicaNotice.text(for: Teams.team(source: source), now: Date(timeIntervalSince1970: 1_795_000_000))
        #expect(text?.hasSuffix(oneLine) == true)
    }

    @Test("a decision that did not get through says the node's reason on one line, kept on the device or in the node's list")
    func decided() throws {
        let envelope = DecisionEnvelope(id: "id-1", kind: .answer, org: "acme", team: "app", target: "r-1", text: "ok", choice: "a", account: "alice", at: "2026-11-27T10:00:00Z")
        var kept = PendingDecision(
            itemID: "acme:app:r-1", signed: SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: "Pay?", choiceLabel: "Approve"), isComment: false, createdAt: now
        )
        kept.failedForTest(.init(reason: reason, isFinal: false))
        let logged = try JSONDecoder().decode(
            DecisionEntry.self,
            from: Data(#"{"id":"n-1","org":"acme","team":"app","kind":"answer","target":"r-x","title":"Ship?","text":"","choice":"a","choiceLabel":"Yes","decidedAt":"2026-11-27T10:30:00Z","state":{"kind":"refused","message":"First line\nSecond line"}}"#.utf8)
        )
        let rows = DecidedRows.rows(pending: [kept], recent: [logged])
        #expect(rows.map(\.outcome) == [
            .failed(reason: oneLine, canSendAgain: true, canDiscard: false), .failed(reason: oneLine, canSendAgain: false, canDiscard: false),
        ])
    }
}
