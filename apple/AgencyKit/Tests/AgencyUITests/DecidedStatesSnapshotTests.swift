#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI
import Testing
@testable import AgencyUI

/// What was decided lately, with a decision kept on the device in each state it can be in, drawn at phone width: being sent, tried again, refused by the node, refused later by
/// the team's node, and, with the sign-in gone, one that waits alone and several together. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("Kept decisions, rendered", .serialized)
struct DecidedStatesSnapshotTests {
    private let now = UIFixtures.now

    private func expectFits(_ result: Snapshot.Result, _ name: String, sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
        #expect(result.size.width == Snapshot.phoneWidth, "\(name) is \(result.size.width) points wide", sourceLocation: sourceLocation)
        #expect(result.size.height > 40, sourceLocation: sourceLocation)
    }

    private func pending(_ number: Int, title: String = "請求書を承認しますか？") -> PendingDecision {
        let envelope = DecisionEnvelope(id: "id-\(number)", kind: .answer, org: "acme", team: "app", target: "r-\(number)", text: "", choice: "a", account: "alice", at: "2026-11-27T10:00:00Z")
        return PendingDecision(
            itemID: "acme:app:r-\(number)", signed: SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: title, choiceLabel: "承認する"),
            isComment: false, createdAt: now.addingTimeInterval(-Double(number) * 60)
        )
    }

    private func retrying(_ number: Int, in seconds: TimeInterval? = 300) -> PendingDecision {
        var entry = pending(number)
        entry.recordFailure(reason: "HTTP 503", isFinal: false, retryAt: seconds.map { now.addingTimeInterval($0) })
        return entry
    }

    private func refused(_ number: Int) -> PendingDecision {
        var entry = pending(number)
        entry.failedForTest(.init(reason: "このデバイスは組織に登録されていません", isFinal: true))
        return entry
    }

    private func capture(_ name: String, _ rows: [DecidedRow], isSignInEnded: Bool = false) {
        let view = DecidedRowsView(rows: rows, failure: nil, now: now, isSignInEnded: isSignInEnded, onSendAgain: { _ in }, onDiscard: { _ in })
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture(name, view, scheme: scheme), "\(name) (\(scheme))")
        }
    }

    @Test("each state of a kept decision, one row each")
    func states() throws {
        capture("kept-sending", DecidedRows.rows(pending: [pending(1)], recent: []))
        capture("kept-retrying", DecidedRows.rows(pending: [retrying(1)], recent: []))
        capture("kept-refused", DecidedRows.rows(pending: [refused(1)], recent: []))
        var expired = pending(1)
        expired.stopForAge()
        capture("kept-expired", DecidedRows.rows(pending: [expired], recent: []))
        let log = try JSONDecoder().decode(DecisionEntry.self, from: Data("""
        {"id":"n-1","org":"acme","team":"app","kind":"answer","target":"r-x","title":"出張を承認しますか？","text":"","choice":"a","choiceLabel":"承認する",
         "decidedAt":"2026-11-27T10:30:00Z","state":{"kind":"refused","message":"この決定をする権限がありません"}}
        """.utf8))
        capture("refused-later", DecidedRows.rows(pending: [], recent: [log]))
    }

    @Test("the sign-in is gone: one decision that waits says so on its row, several say it once at the head of the group")
    func signInPaused() {
        capture("paused-one", DecidedRows.rows(pending: [retrying(1)], recent: []), isSignInEnded: true)
        capture("paused-several", DecidedRows.rows(pending: [pending(1), retrying(2, in: nil), retrying(3)], recent: []), isSignInEnded: true)
        capture("paused-with-a-refusal", DecidedRows.rows(pending: [refused(1), pending(2), retrying(3)], recent: []), isSignInEnded: true)
    }
}
#endif
