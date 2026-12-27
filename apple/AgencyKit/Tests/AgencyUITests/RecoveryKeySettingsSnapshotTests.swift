#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The screen of リカバリーキー at phone width: an org whose key is made (with and without the day), one whose key is not made, one the node did not say for, several orgs, and an id that is
/// not put into a command. Nothing is wider than the screen, and the recovery words are nowhere. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Recovery key screen renderings", .serialized)
struct RecoveryKeySettingsSnapshotTests {
    private func page(_ keys: [OrgRecoveryKey]) -> some View {
        // The page's own scroll view draws nothing in a rendering: its content is drawn as it is laid out in it.
        VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
            SettingsHead(.recoveryKey)
            RecoveryKeyContent(keys: keys)
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @Test("each state of a key, several orgs, and an id that is not put into a command, light and dark, none wider than the screen")
    func drawn() {
        let day = Date(timeIntervalSince1970: 1_796_299_200)
        let states: [(String, [OrgRecoveryKey])] = [
            ("recovery-key-made", [OrgRecoveryKey(org: "acme", orgLabel: "Acme", state: .made, madeAt: day)]),
            ("recovery-key-made-no-day", [OrgRecoveryKey(org: "acme", orgLabel: "Acme", state: .made)]),
            ("recovery-key-not-made", [OrgRecoveryKey(org: "acme", orgLabel: "Acme", state: .notMade)]),
            ("recovery-key-not-known", [OrgRecoveryKey(org: "acme", orgLabel: "Acme", state: .notKnown)]),
            ("recovery-key-orgs", [
                OrgRecoveryKey(org: "acme", orgLabel: "Acme", state: .notMade),
                OrgRecoveryKey(org: "lab", orgLabel: "Lab", state: .made, madeAt: day),
                OrgRecoveryKey(org: "club", orgLabel: "Club", state: .notKnown),
            ]),
            ("recovery-key-odd-id", [OrgRecoveryKey(org: "Not an id; rm", orgLabel: "Acme", state: .made, madeAt: day)]),
            ("recovery-key-long-label", [OrgRecoveryKey(org: "acme", orgLabel: String(repeating: "とても長い組織の名前", count: 8), state: .notMade)]),
        ]
        for (name, keys) in states {
            for scheme in [ColorScheme.light, .dark] {
                let result = Snapshot.capture(name, page(keys), scheme: scheme)
                #expect(!result.png.isEmpty)
                #expect(result.size.width == Snapshot.phoneWidth, "\(name): \(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
            }
        }
    }
}
#endif
