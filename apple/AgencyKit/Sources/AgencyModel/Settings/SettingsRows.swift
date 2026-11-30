import Foundation

/// One screen of the settings, as a row of the list: the rows the app has, which the web's seven (and the two it has and this app has not: the key's backup, the colour and
/// the language) are the same names of.
public enum SettingsRow: String, CaseIterable, Identifiable, Sendable {
    /// The browsers and apps that can sign the owner's decisions: this app's list of devices.
    case devices
    /// Whether the owner is asked to confirm before a decision is signed and sent.
    case confirm
    /// The home node, the others this device knows, and the way to leave.
    case node
    /// How fast the node answers.
    case speed
    /// What the app tells the owner while it is closed, and the widgets.
    case notice

    public var id: String { rawValue }
}

/// A heading of the list and the rows under it.
public struct SettingsGroup: Identifiable, Equatable, Sendable {
    public let heading: String
    public let rows: [SettingsRow]

    public var id: String { heading }

    public init(heading: String, rows: [SettingsRow]) {
        self.heading = heading
        self.rows = rows
    }
}

/// How the rows are put under headings: the one place to change when a row moves. A heading with no row the app has is not drawn.
public enum SettingsGroups {
    public static let standard: [SettingsGroup] = [
        SettingsGroup(heading: Ja.Settings.security, rows: [.devices, .confirm]),
        SettingsGroup(heading: Ja.Settings.connections, rows: [.node, .speed]),
        SettingsGroup(heading: Ja.Settings.notifications, rows: [.notice]),
    ]

    /// The first row, which is open when the settings are: a list beside a detail has something in the detail from the start.
    public static var first: SettingsRow { standard.first?.rows.first ?? .confirm }
}

/// What each row says at its right end, from what the app knows.
public struct SettingsValues: Equatable, Sendable {
    /// How many devices can sign, once the list is read.
    public let deviceCount: Int?
    public let isConfirmationRequired: Bool
    /// Whether the app tells the owner while it is closed: any kind of notification is on.
    public let isNoticeOn: Bool
    public let homeNodeHost: String

    public init(deviceCount: Int?, isConfirmationRequired: Bool, isNoticeOn: Bool, homeNodeHost: String) {
        self.deviceCount = deviceCount
        self.isConfirmationRequired = isConfirmationRequired
        self.isNoticeOn = isNoticeOn
        self.homeNodeHost = homeNodeHost
    }

    /// The words at the right of a row; none when there is nothing true to say yet (a count that has not been read is not 0).
    public func text(of row: SettingsRow) -> String? {
        switch row {
        case .devices: deviceCount.map(Ja.Settings.devicesCount)
        case .confirm: isConfirmationRequired ? Ja.InboxItem.confirmShown : Ja.InboxItem.confirmHidden
        case .node: homeNodeHost
        case .speed: nil
        case .notice: isNoticeOn ? Ja.Settings.on : Ja.Settings.off
        }
    }
}
