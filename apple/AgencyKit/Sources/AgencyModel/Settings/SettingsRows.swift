import AgencyAPI
import AgencyKit
import Foundation

/// One screen of the settings, as a row of the list: the rows the app has, which the web's seven (and the two it has and this app has not: the key's backup, the colour and
/// the language) are the same names of.
public enum SettingsRow: String, CaseIterable, Identifiable, Sendable {
    /// The account the app is signed in as.
    case account
    /// The browsers and apps that can sign the owner's decisions: this app's list of devices.
    case devices
    /// Whether the owner is asked to confirm before a decision is signed and sent.
    case confirm
    /// Whether the key that gets an org back when its root key is lost exists, for the orgs this node holds the root key of.
    case recoveryKey
    /// The home node, the others this device knows, and the way to leave.
    case node
    /// How fast the node answers.
    case speed
    /// The people of the orgs this node holds the root of.
    case members
    /// The versions of those orgs the node keeps, and what each changed.
    case history
    /// The plugins the node can run, on or off.
    case plugins
    /// What the app tells the owner while it is closed, and the widgets.
    case notice
    /// Whether the microphone in the composer listens, in which language, and where the audio is turned into words.
    case voice

    public var id: String { rawValue }
}

/// A heading of the list and the rows under it. The account's row stands by itself at the top, under none.
public struct SettingsGroup: Identifiable, Equatable, Sendable {
    public let heading: String?
    public let rows: [SettingsRow]

    public var id: String { heading ?? SettingsRow.account.id }

    public init(heading: String?, rows: [SettingsRow]) {
        self.heading = heading
        self.rows = rows
    }
}

/// How the rows are put under headings: the one place to change when a row moves. A heading with no row the app has is not drawn.
public enum SettingsGroups {
    public static let standard: [SettingsGroup] = offering(
        isSpeedOffered: true, isPeopleOffered: true, isHistoryOffered: true, isPluginsOffered: true, isRecoveryKeyOffered: true, isAccountOffered: true)

    /// The groups for the node's stores: the speed row and the people row are the owner's, so each is left out when there is no store, and when the node has refused it (the speeds)
    /// or has no org of the viewer's to give (the people).
    @MainActor
    public static func offering(
        speed: NodeSpeedStore?, people: OrgPeopleStore?, history: OrgHistoryStore?, plugins: PluginsSettingsStore?, recoveryKeys: OrgRecoveryKeysStore? = nil,
        account: SettingsAccount = .absent
    ) -> [SettingsGroup] {
        offering(
            isSpeedOffered: speed.map { !$0.isHidden } ?? false, isPeopleOffered: people?.isOffered ?? false, isHistoryOffered: history?.isOffered ?? false,
            isPluginsOffered: plugins?.isOffered ?? false, isRecoveryKeyOffered: recoveryKeys.map { $0.isOffered || $0.isPending } ?? false,
            isAccountOffered: account != .absent)
    }

    /// The groups, with the node's speeds left out when the node says they are not the viewer's (the row is the owner's, as the section is), and the group of the org left out when
    /// there is no org whose people are the viewer's: a heading with no row is not drawn.
    public static func offering(
        isSpeedOffered: Bool, isPeopleOffered: Bool = false, isHistoryOffered: Bool = false, isPluginsOffered: Bool = false, isRecoveryKeyOffered: Bool = false,
        isAccountOffered: Bool = false
    ) -> [SettingsGroup] {
        [
            SettingsGroup(heading: nil, rows: isAccountOffered ? [.account] : []),
            SettingsGroup(heading: Ja.Settings.security, rows: [.devices, .confirm] + (isRecoveryKeyOffered ? [.recoveryKey] : [])),
            SettingsGroup(heading: Ja.Settings.connections, rows: isSpeedOffered ? [.node, .speed] : [.node]),
            SettingsGroup(heading: Ja.Settings.organization, rows: (isPeopleOffered ? [.members] : []) + (isHistoryOffered ? [.history] : []) + (isPluginsOffered ? [.plugins] : [])),
            SettingsGroup(heading: Ja.Settings.notifications, rows: [.notice]),
            SettingsGroup(heading: Ja.Settings.input, rows: [.voice]),
        ].filter { !$0.rows.isEmpty }
    }

    /// The row that is open when the settings are, so that a list beside a detail has something in the detail from the start: the first under a heading, the
    /// account's row being a way to its own screen.
    public static var first: SettingsRow { standard.first { $0.heading != nil }?.rows.first ?? .confirm }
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

/// What the people row says at its right end: how many people and agents the orgs hold, that the node could not be read, or nothing while it has not answered.
public enum SettingsPeople: Equatable, Sendable {
    /// The node has not answered yet: nothing is said, which is not "no one".
    case unread
    case unreadable
    case counts(people: Int, agents: Int?)

    @MainActor
    public init(_ store: OrgPeopleStore?) {
        guard let store else { self = .unread; return }
        let wholes = store.readings.compactMap(\.whole)
        if wholes.isEmpty {
            self = store.readings.isEmpty ? .unread : (store.readings.contains { if case .unreadable = $0 { true } else { false } } ? .unreadable : .unread)
            return
        }
        // Every org must be read for a count to be the whole's: the agents are summed only when every org says its own.
        guard wholes.count == store.readings.count else { self = .unread; return }
        let agents = wholes.map(\.agentCount)
        let people = wholes.reduce(into: 0) { $0 += $1.people.count }
        self = .counts(people: people, agents: agents.contains(nil) ? nil : agents.compactMap { $0 }.reduce(into: 0) { $0 += $1 })
    }

    public var text: String? {
        switch self {
        case .unread: nil
        case .unreadable: Ja.Settings.unreadable
        case .counts(let people, let agents): agents.map { Ja.Settings.Members.peopleAndAgents(people: people, agents: $0) } ?? Ja.Settings.Members.people(people)
        }
    }
}

/// What the history row says at its right end: the newest version of the org, that the node could not be read, or nothing while it has not answered, and nothing when more than one org
/// is read (each has its own newest).
public enum SettingsHistory: Equatable, Sendable {
    /// The node has not answered yet, or says nothing that is one thing: nothing is said, which is not "no version".
    case unsaid
    case unreadable
    case newest(Int)

    @MainActor
    public init(_ store: OrgHistoryStore?) {
        guard let store, store.readings.count == 1, let reading = store.readings.first else { self = .unsaid; return }
        if case .unreadable = reading { self = .unreadable; return }
        self = reading.whole?.latest.map { .newest($0) } ?? .unsaid
    }

    public var text: String? {
        switch self {
        case .unsaid: nil
        case .unreadable: Ja.Settings.unreadable
        case .newest(let version): Ja.Settings.History.version(version)
        }
    }
}

/// What the recovery key row says at its right end: the worst of the orgs' keys (a missing key is what the owner has to act on), or nothing while the node has not answered.
public enum SettingsRecoveryKey: Equatable, Sendable {
    /// The node has not answered yet: nothing is said, which is not "no key".
    case unsaid
    case state(RecoveryKeyState.State)

    @MainActor
    public init(_ store: OrgRecoveryKeysStore?) {
        guard let keys = store?.keys, let worst = OrgRecoveryKey.worst(of: keys) else { self = .unsaid; return }
        self = .state(worst)
    }

    public var text: String? {
        switch self {
        case .unsaid: nil
        case .state(let state): Ja.Settings.RecoveryKey.value(state)
        }
    }
}

/// What the plugins row says at its right end: how many are on, from a list the node gave; nothing before it answered, and that it could not be read.
public enum SettingsPlugins: Equatable, Sendable {
    case unsaid
    case unreadable
    case on(Int)

    @MainActor
    public init(_ store: PluginsSettingsStore?) {
        switch store?.reading {
        case .unreadable: self = .unreadable
        case .complete(let catalog, _): self = .on(catalog.isOn.count)
        default: self = .unsaid
        }
    }

    public var text: String? {
        switch self {
        case .unsaid: nil
        case .unreadable: Ja.Settings.unreadable
        case .on(let count): Ja.Settings.Plugins.on(count)
        }
    }
}

/// What the account's row says: the name the home node gives the account the app is signed in as.
public enum SettingsAccount: Equatable, Sendable {
    /// The node has not answered yet.
    case unread
    /// The account could not be read, and none was read before.
    case unreadable
    /// The viewer is a guest, who has no account to name: there is no row.
    case absent
    case named(String)

    public init(standing: Standing, label: String?, isReadFailing: Bool) {
        if standing.isGuest {
            self = .absent
        } else if let label {
            self = .named(label)
        } else {
            self = isReadFailing ? .unreadable : .unread
        }
    }

    @MainActor
    public init(_ desk: DeskStore) {
        self.init(standing: desk.standing, label: desk.accountLabel, isReadFailing: desk.isReadFailing)
    }

    /// The name, only where the node has given one.
    public var name: String? {
        if case .named(let name) = self { name } else { nil }
    }

    public var text: String? {
        switch self {
        case .unread, .absent: nil
        case .unreadable: Ja.Settings.unreadable
        case .named(let name): name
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
    /// What the system lets the app do about notifications, once it has been read; the row follows it, not only the owner's choices.
    public let noticeAuthorization: NotificationAuthorization?
    public let homeNodeHost: String
    public let speed: SettingsSpeed
    public let voice: SettingsVoice
    public let people: SettingsPeople
    public let history: SettingsHistory
    public let plugins: SettingsPlugins
    public let recoveryKey: SettingsRecoveryKey
    public let account: SettingsAccount
    /// The list of devices could not be read, and none was read before: the row says so instead of waiting.
    public let isDevicesUnreadable: Bool

    public init(
        deviceCount: Int?, isConfirmationRequired: Bool, isNoticeOn: Bool, homeNodeHost: String, speed: SettingsSpeed = .unread, voice: SettingsVoice = .on(.japanese),
        people: SettingsPeople = .unread, history: SettingsHistory = .unsaid, plugins: SettingsPlugins = .unsaid, recoveryKey: SettingsRecoveryKey = .unsaid,
        isDevicesUnreadable: Bool = false, noticeAuthorization: NotificationAuthorization? = nil, account: SettingsAccount = .unread
    ) {
        self.deviceCount = deviceCount
        self.isConfirmationRequired = isConfirmationRequired
        self.isNoticeOn = isNoticeOn
        self.noticeAuthorization = noticeAuthorization
        self.homeNodeHost = homeNodeHost
        self.speed = speed
        self.voice = voice
        self.people = people
        self.history = history
        self.plugins = plugins
        self.recoveryKey = recoveryKey
        self.account = account
        self.isDevicesUnreadable = isDevicesUnreadable
    }

    /// What the notifications row says: not "on" where the system keeps the app from telling the owner, or has not been asked yet, whatever the owner chose in the app. Before the system
    /// has been read it says what the owner chose.
    private var noticeText: String {
        switch noticeAuthorization {
        case .denied: Ja.Settings.offInSystem
        case .notDetermined: Ja.Settings.off
        case .authorized, nil: isNoticeOn ? Ja.Settings.on : Ja.Settings.off
        }
    }

    /// The words at the right of a row; none when there is nothing true to say yet (a count that has not been read is not 0).
    public func text(of row: SettingsRow) -> String? {
        switch row {
        case .account: account.text
        case .devices: deviceCount.map(Ja.Settings.devicesCount) ?? (isDevicesUnreadable ? Ja.Settings.unreadable : nil)
        case .confirm: isConfirmationRequired ? Ja.InboxItem.confirmShown : Ja.InboxItem.confirmHidden
        case .recoveryKey: recoveryKey.text
        case .node: homeNodeHost
        case .speed: speed.text
        case .members: people.text
        case .history: history.text
        case .plugins: plugins.text
        case .notice: noticeText
        case .voice: voice.text
        }
    }

    /// The name whose face stands before a row's title: the account's, once the node has given it. No other row has one.
    public func face(of row: SettingsRow) -> String? {
        row == .account ? account.name : nil
    }

    /// Whether the value of a row is still to come from the node, so that the row draws a bar where the value will be instead of nothing. A value the node will not give (the history
    /// of more than one org, a count that could not be read) is not waited for.
    public func isWaiting(for row: SettingsRow) -> Bool {
        switch row {
        case .account: account == .unread
        case .devices: deviceCount == nil && !isDevicesUnreadable
        case .speed: speed == .unread
        case .members: people == .unread
        case .recoveryKey: recoveryKey == .unsaid
        case .confirm, .node, .history, .plugins, .notice, .voice: false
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
