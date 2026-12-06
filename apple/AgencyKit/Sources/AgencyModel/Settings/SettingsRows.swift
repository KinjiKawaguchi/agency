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
    /// Whether the microphone in the composer listens, in which language, and where the audio is turned into words.
    case voice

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
    public static let standard: [SettingsGroup] = offering(isSpeedOffered: true)

    /// The groups for the node's speed store: the row is the owner's, so it is left out when there is no store and when the node has refused the speeds.
    @MainActor
    public static func offering(speed: NodeSpeedStore?) -> [SettingsGroup] {
        offering(isSpeedOffered: speed.map { !$0.isHidden } ?? false)
    }

    /// The groups, with the node's speeds left out when the node says they are not the viewer's (the row is the owner's, as the section is).
    public static func offering(isSpeedOffered: Bool) -> [SettingsGroup] {
        [
            SettingsGroup(heading: Ja.Settings.security, rows: [.devices, .confirm]),
            SettingsGroup(heading: Ja.Settings.connections, rows: isSpeedOffered ? [.node, .speed] : [.node]),
            SettingsGroup(heading: Ja.Settings.notifications, rows: [.notice]),
            SettingsGroup(heading: Ja.Settings.input, rows: [.voice]),
        ]
    }

    /// The first row, which is open when the settings are: a list beside a detail has something in the detail from the start.
    public static var first: SettingsRow { standard.first?.rows.first ?? .confirm }
}

/// What the speed row says at its right end: the median of the node's reads over the last day, that nothing was measured, or that it could not be read.
public enum SettingsSpeed: Equatable, Sendable {
    /// The node has not answered yet: nothing is said, which is not "not measured".
    case unread
    case unreadable
    case notMeasured
    case median(String)

    public init(_ reading: NodeSpeedReading) {
        switch reading {
        case .loading, .partial: self = .unread
        case .complete(.ready(let speed), _): self = speed.inNodeReads?.p50.map { .median(Ja.NodeSpeed.bound($0)) } ?? .notMeasured
        case .complete(.unavailable, _): self = .notMeasured
        case .unreadable: self = .unreadable
        }
    }

    public var text: String? {
        switch self {
        case .unread: nil
        case .unreadable: Ja.Settings.unreadable
        case .notMeasured: Ja.Settings.notMeasured
        case .median(let text): text
        }
    }
}

/// What each row says at its right end, from what the app knows.
public struct SettingsValues: Equatable, Sendable {
    /// How many devices can sign, once the list is read.
    public let deviceCount: Int?
    public let isConfirmationRequired: Bool
    /// Whether the app tells the owner while it is closed: any kind of notification is on.
    public let isNoticeOn: Bool
    public let homeNodeHost: String
    public let speed: SettingsSpeed
    public let voice: SettingsVoice

    public init(
        deviceCount: Int?, isConfirmationRequired: Bool, isNoticeOn: Bool, homeNodeHost: String, speed: SettingsSpeed = .unread, voice: SettingsVoice = .on(.japanese)
    ) {
        self.deviceCount = deviceCount
        self.isConfirmationRequired = isConfirmationRequired
        self.isNoticeOn = isNoticeOn
        self.homeNodeHost = homeNodeHost
        self.speed = speed
        self.voice = voice
    }

    /// The words at the right of a row; none when there is nothing true to say yet (a count that has not been read is not 0).
    public func text(of row: SettingsRow) -> String? {
        switch row {
        case .devices: deviceCount.map(Ja.Settings.devicesCount)
        case .confirm: isConfirmationRequired ? Ja.InboxItem.confirmShown : Ja.InboxItem.confirmHidden
        case .node: homeNodeHost
        case .speed: speed.text
        case .notice: isNoticeOn ? Ja.Settings.on : Ja.Settings.off
        case .voice: voice.text
        }
    }
}

/// What the voice row says at its right end: off, on with the language it listens in, or that the language cannot be recognized here.
public enum SettingsVoice: Equatable, Sendable {
    case off
    case on(SpeechLanguage)
    case unavailable

    public var text: String {
        switch self {
        case .off: Ja.Settings.off
        case .on(let language): "\(Ja.Settings.on) · \(language.name)"
        case .unavailable: Ja.Settings.unavailable
        }
    }
}
