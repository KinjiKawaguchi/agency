#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The screen of the row リカバリーキー: what the node says of each org's recovery key, and the command that makes it or replaces it. No button makes the key, and its 24 words are never here:
/// they appear only on the screen where the command runs.
public struct RecoveryKeySettingsPage: View {
    private let store: OrgRecoveryKeysStore?

    public init(store: OrgRecoveryKeysStore?) { self.store = store }

    public var body: some View {
        SettingsPage {
            SettingsHead(.recoveryKey)
            if let keys = store?.keys { RecoveryKeyContent(keys: keys) }
        }
    }
}

/// The page's content, without the store: one block for each org whose root key the node holds, then, once, where the recovery words appear.
struct RecoveryKeyContent: View {
    let keys: [OrgRecoveryKey]

    var body: some View {
        ForEach(keys) { key in
            SettingsBlock {
                SettingsLine {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(Ja.Settings.RecoveryKey.sentence(for: key)).wrapping()
                        if key.state != .notKnown {
                            Text(key.state == .made ? Ja.Settings.RecoveryKey.toReplace : Ja.Settings.RecoveryKey.toMake).font(.footnote).foregroundStyle(.secondary).wrapping()
                            Text(key.command).font(.system(.footnote, design: .monospaced)).textSelection(.enabled).wrapping()
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        Text(Ja.Settings.RecoveryKey.words).font(.footnote).foregroundStyle(.secondary).wrapping().padding(.leading, Theme.rowInset)
    }
}
#endif
