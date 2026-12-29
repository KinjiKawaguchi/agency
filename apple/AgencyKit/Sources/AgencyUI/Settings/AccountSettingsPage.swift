#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The screen of the account's row: the name the home node gives the signed-in account. A bar while it has not answered and that it could not be read when it
/// could not, never a word in the name's place. The app signs with its own device key and has no session to end, so there is no sign-out here.
public struct AccountSettingsPage: View {
    private let account: SettingsAccount

    public init(account: SettingsAccount) { self.account = account }

    public var body: some View {
        SettingsPage {
            SettingsHead(.account)
            SettingsBlock {
                SettingsLine {
                    switch account {
                    case .named(let name): Text(name).font(.title3.bold()).wrapping()
                    case .unread: Text("00000000").font(.title3.bold()).redacted(reason: .placeholder).accessibilityLabel(Ja.Settings.loading)
                    case .unreadable: Text(Ja.Settings.unreadable).foregroundStyle(.secondary)
                    case .absent: EmptyView()
                    }
                }
            }
        }
    }
}
#endif
