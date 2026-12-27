#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The screen of 組織の変更履歴 at phone width: the versions newest first, a long unbroken change, the states a version can be in (not kept, a signature that is not right, a fork, counted
/// from an older version, no change written), two orgs, and the states before the answer and after a failure. Nothing is wider than the screen. With `AGENCY_SNAPSHOT_DIR` set, each test
/// leaves a PNG to look at.
@MainActor
@Suite("History screen renderings", .serialized)
struct HistorySettingsSnapshotTests {
    private func history(_ org: String, label: String, _ entries: [HistoryEntry]) -> OrgHistoryReading {
        .complete(OrgHistory(org: org, orgLabel: label, entries: entries))
    }

    private func version(_ number: Int, at: String, _ changes: [String], signature: HistoryEntry.Signature = .valid) -> HistoryEntry {
        HistoryEntry(version: number, at: at, signature: signature, changes: changes)
    }

    private func page(_ readings: [OrgHistoryReading]) -> some View {
        // The page's own scroll view draws nothing in a rendering: its content is drawn as it is laid out in it.
        VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
            SettingsHead(.history)
            OrgHistoryContent(readings: readings, onTryAgain: {})
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var sample: [HistoryEntry] {
        [
            version(28, at: "2026-11-30T09:27:00Z", ["組織を「単位」の形に移した。エージェントを 6 体足した。"]),
            version(29, at: "2026-11-30T09:58:00Z", ["リカバリーキーを足した。"]),
            version(30, at: "2026-11-30T09:59:00Z", ["組織の鍵を、新しい鍵に移した。"]),
            version(31, at: "2026-11-30T16:33:00Z", ["デザインチームを足した。メンバーの alice を足した。"]),
            version(32, at: "2026-12-01T02:14:00Z", ["開発部と基盤チームを足した。ノードを 2 台足した。"]),
        ]
    }

    @Test("the versions newest first, a long change, the states of a version, two orgs, and the states before the answer and after a failure")
    func drawn() {
        let odd: [HistoryEntry] = [
            HistoryEntry(version: 1, at: "2026-11-01T01:00:00Z", signature: .valid, changes: [UIFixtures.unbrokenID]),
            HistoryEntry(version: 2, isKept: false),
            HistoryEntry(version: 3, at: "2026-11-02T01:00:00Z", signature: .notChecked, comparedWith: 1, changes: ["メンバーの alice を足した。"]),
            HistoryEntry(version: 4, at: "2026-11-03T01:00:00Z", signature: .invalid, follows: false, changes: []),
        ]
        let signers: [HistoryEntry] = [
            HistoryEntry(version: 1, at: "2026-11-24T12:00:00Z", signature: .valid, signedBy: "root key 3f9c-a1b2-77d0-e4c5", changes: ["組織を作った。"]),
            HistoryEntry(version: 2, at: "2026-11-25T12:00:00Z", signature: .valid, signedBy: "agent scout, with key 3f9c-a1b2 of unit dev, marked by the root’s node, asked as \"staffing\"", unit: "dev", agent: "scout", changes: ["エージェントを足した。"]),
            HistoryEntry(version: 3, at: "2026-11-26T12:00:00Z", signature: .valid, signedBy: "alice, with key 77d0-e4c5 of unit dev, marked by the root’s node", unit: "dev", changes: ["メンバーの alice を足した。"]),
            HistoryEntry(version: 4, at: "2026-11-27T12:00:00Z", signature: .invalid, signedBy: "root key 9a9a-1111", changes: ["鍵を移した。"]),
        ]
        let states: [(String, [OrgHistoryReading])] = [
            ("history-signers", [history("acme", label: "Acme", signers)]),
            ("history-sample", [history("acme", label: "Acme", sample)]),
            ("history-states", [history("acme", label: "Acme", odd)]),
            ("history-empty", [history("acme", label: "Acme", [])]),
            ("history-two-orgs", [history("acme", label: "Acme", sample), history("lab", label: "Lab", Array(sample.prefix(2)))]),
            ("history-loading", [.loading]),
            ("history-unreadable", [.unreadable(failures: [ReadFailure(why: OrgHistoryStore.noReason)])]),
            ("history-failed", [.unreadable(failures: [ReadFailure(why: "HTTP 502")])]),
        ]
        for (name, readings) in states {
            for scheme in [ColorScheme.light, .dark] {
                let result = Snapshot.capture(name, page(readings), scheme: scheme)
                #expect(!result.png.isEmpty)
                #expect(result.size.width == Snapshot.phoneWidth, "\(name): \(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
            }
        }
    }
}
#endif
