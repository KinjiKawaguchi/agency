import AgencyAPI
import Foundation

/// The kinds of notification the node sends to a closed app. A subset of the kinds of news: a participant
/// who waits and a work item that is blocked are states, not items, and are shown in the app only.
public enum PushKind: String, CaseIterable, Comparable, Sendable {
    case request
    case device
    case decision
    /// An AI agent replied to a message: sent only by a node that lists `agentMessages`, and never with the reply's text.
    case reply
    /// A team's node on another node has not answered the owner's node for 24 hours, or answers again: sent only by a node that lists
    /// `teamNodeNotices`.
    case teamNode
    /// An agent's unit key signed a version of an org the owner is the root of (an agent-held delegation): sent only by a node that lists `unitNotices`,
    /// with the node's own words, written from the difference and never from the agent's.
    case unit
    /// A rule of a unit's plugin is broken: sent only by a node that lists `ruleActions`, in the node's fixed words, which carry the unit's label and never the rule, a
    /// measure or a limit.
    case rule

    public static func < (left: PushKind, right: PushKind) -> Bool { left.sortOrder < right.sortOrder }

    private var sortOrder: Int { Self.allCases.firstIndex(of: self) ?? 0 }

    /// The kind of news this is the push for; none for a reply, a team's node, an agent's change of a unit or a broken rule, which make no banner of their own yet.
    public var eventKind: EventKind? {
        switch self {
        case .request: .request
        case .device: .device
        case .decision: .decision
        case .reply, .teamNode, .unit, .rule: nil
        }
    }

    /// Whether the node sends this kind: a reply only when it lists `agentMessages`, a team's node only when it lists `teamNodeNotices`, an agent's change of a
    /// unit only when it lists `unitNotices`, a broken rule only when it lists `ruleActions`, since an older node refuses a kind it does not know (400) and a registration is never made for what the node cannot send.
    public func isOffered(by about: About?) -> Bool {
        switch self {
        case .reply: about?.has(.agentMessages) == true
        case .teamNode: about?.has(.teamNodeNotices) == true
        case .unit: about?.has(.unitNotices) == true
        case .rule: about?.has(.ruleActions) == true
        case .request, .device, .decision: true
        }
    }

    /// The kinds the node sends, in the fixed order.
    public static func offered(by about: About?) -> [PushKind] {
        allCases.filter { $0.isOffered(by: about) }
    }
}

/// What the owner wants to be told, for one home node: the banners while the app is open (any kind of
/// news) and the pushes while it is closed (a `PushKind` each). Every kind starts on.
public struct NotificationPreferences: Equatable, Sendable {
    public var bannerKinds: Set<EventKind>
    public var pushKinds: Set<PushKind>

    public static let standard = NotificationPreferences(bannerKinds: Set(EventKind.allCases), pushKinds: Set(PushKind.allCases))

    public init(bannerKinds: Set<EventKind>, pushKinds: Set<PushKind>) {
        self.bannerKinds = bannerKinds
        self.pushKinds = pushKinds
    }

    /// The `events` the push token is registered with, in a fixed order: what the node sends this phone.
    public var pushEventNames: [String] { pushKinds.sorted().map(\.rawValue) }

    /// The `events` to register with a node that says `about` of itself: the kinds wanted that it sends, in the fixed order.
    public func pushEventNames(offeredBy about: About?) -> [String] {
        pushKinds.filter { $0.isOffered(by: about) }.sorted().map(\.rawValue)
    }
}

extension NotificationPreferences: Codable {
    private enum CodingKeys: String, CodingKey { case banners, pushes, offeredPushes }

    /// The push kinds that existed when the choices were first written, which is all a value stored without `offeredPushes` can have been
    /// shown: a kind added since was never offered to that owner, so it starts on for them as it does for a new one.
    private static let pushKindsOfTheFirstFormat: Set<PushKind> = [.request, .device, .decision]

    /// Names are stored, not positions, so a name that is no longer known is dropped and the rest are kept. A push kind that the stored value
    /// never offered (it is not in `offeredPushes`) is on, and one that was offered and is not in `pushes` is off: the owner turned it off.
    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        let banners = try values.decode([String].self, forKey: .banners)
        let pushes = try values.decode([String].self, forKey: .pushes)
        let offered = try values.decodeIfPresent([String].self, forKey: .offeredPushes)
            .map { names in Set(PushKind.allCases.filter { names.contains($0.rawValue) }) } ?? Self.pushKindsOfTheFirstFormat
        bannerKinds = Set(EventKind.allCases.filter { banners.contains($0.name) })
        pushKinds = Set(PushKind.allCases.filter { pushes.contains($0.rawValue) || !offered.contains($0) })
    }

    public func encode(to encoder: Encoder) throws {
        var values = encoder.container(keyedBy: CodingKeys.self)
        try values.encode(EventKind.allCases.filter { bannerKinds.contains($0) }.map(\.name), forKey: .banners)
        try values.encode(pushEventNames, forKey: .pushes)
        try values.encode(PushKind.allCases.map(\.rawValue), forKey: .offeredPushes)
    }
}
