import Foundation

/// The entries of the app, in the order the tab bar (iPhone) and the sidebar or rail (iPad, Mac) list them: the inbox, the talk with agents, the organization and the settings.
/// The team overview and the results are pages of the organization until the unit page carries them (`OrganizationPage`).
public enum AppTab: CaseIterable, Hashable, Sendable {
    case desk, talk, organization, settings

    public var title: String {
        switch self {
        case .desk: Ja.Tabs.desk
        case .talk: Ja.Tabs.talk
        case .organization: Ja.Tabs.organization
        case .settings: Ja.Tabs.settings
        }
    }

    public var symbol: String {
        switch self {
        case .desk: "tray.full"
        case .talk: "bubble.left.and.bubble.right"
        case .organization: "rectangle.3.group"
        case .settings: "gearshape"
        }
    }
}
