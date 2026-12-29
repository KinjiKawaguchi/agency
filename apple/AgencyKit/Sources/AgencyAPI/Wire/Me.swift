import AgencyProtocol
import Foundation

/// `GET /api/me`: the node's account and everything it can reach.
public struct Me: Decodable, Equatable, Sendable {
    public let account: AccountRef
    public let orgs: [OrgRef]
    public let funding: [Funding]
    /// The node keeps titles and labels off what it sends to devices (`hideTitles` in its `push` setting), because its data
    /// must stay where it is. A client that shows a title outside the app (a widget) then shows none. Left out by a node that
    /// does not say, which counts as `false`.
    public let hidesTitles: Bool
    /// The owner's other home nodes, as this node's configuration names them. Only the node's owner is told; for anyone
    /// else, and for a node that names none, the list is empty.
    public let homeNodes: [HomeNodeRef]
    /// The id this node puts in its pushes (`agency.node`), as the node works it out from its own address; absent from a node
    /// that has none or does not say. An app maps a push to a node by it.
    public let nodeId: String?
    /// The changes others asked an org's root key to sign, which wait for the owner (`agency root-sign`), oldest first. Only the
    /// owner is told; for anyone else, and when none waits, the node leaves it out and the list is empty.
    public let rootChanges: [RootChangeRef]
    /// Whether the root's node signs a held change on the approval of an owner's device (`docs/protocol.md`, "An approval of a held change"): such a node always gives the owner
    /// `rootApprovals`, an empty list included, and an older one leaves it out.
    public let takesApprovals: Bool
    /// Present only when the viewer is a member the node hosts (a guest of it): which member, and in which org. Any `guest` the node says
    /// that is not null counts, whatever its shape: if it says it in another shape, the viewer must still get a guest's pages and not the
    /// owner's menu and refusals. `nil` for anyone else.
    public let guest: GuestRef?

    enum Keys: String, CodingKey { case account, orgs, funding, hidesTitles, homeNodes, nodeId, rootChanges, rootApprovals, guest }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        account = try container.decode(AccountRef.self, forKey: .account)
        orgs = try container.decode([OrgRef].self, forKey: .orgs)
        funding = try container.decode([Funding].self, forKey: .funding)
        hidesTitles = try container.decodeIfPresent(Bool.self, forKey: .hidesTitles) ?? false
        homeNodes = try container.decodeIfPresent([HomeNodeRef].self, forKey: .homeNodes) ?? []
        nodeId = try container.decodeIfPresent(String.self, forKey: .nodeId)
        rootChanges = Self.rootChanges(in: container)
        takesApprovals = (try? container.nestedUnkeyedContainer(forKey: .rootApprovals)) != nil
        guest = Self.guest(in: container)
    }
}

/// A home node a node's configuration names: a label and the address as the node writes it (`home_node_origin`).
public struct HomeNodeRef: Decodable, Equatable, Sendable {
    @Shown public private(set) var label: String
    public let url: String

    public init(label: String, url: String) {
        self.label = label
        self.url = url
    }
}

public struct AccountRef: Decodable, Equatable, Sendable {
    public let id: String
    @Shown public private(set) var label: String
    public let fingerprint: String
}

public struct OrgRef: Decodable, Equatable, Sendable {
    public let id: String
    @Shown public private(set) var label: String
    public let isRoot: Bool
    public let teams: [TeamRef]
    /// A recovery of the org that was started and waits; left out when none does.
    public let recovery: StartedRecovery?
    /// Whether the org has a recovery key, as the node says it. Left out by an older node and by a guest's `Me`, which means the node did not say, never that there is no key.
    public let recoveryKey: RecoveryKeyState?
}

/// What the node says of an org's recovery key: that it is made, that it is not, or (when the answer is not in the form expected) that it did not say. It never carries the key,
/// its fingerprint or its words (docs/protocol.md, `GET /api/me`).
public struct RecoveryKeyState: Decodable, Equatable, Sendable {
    public enum State: Equatable, Sendable { case made, notMade, notKnown }

    public let state: State
    /// When the version that set the current key was signed; left out when the node did not say, when there is no key, and when the time is not one.
    public let madeAt: Instant?

    private enum Keys: String, CodingKey { case isSet, madeAt }

    public init(state: State, madeAt: Instant? = nil) {
        self.state = state
        self.madeAt = state == .made ? madeAt : nil
    }

    /// A `recoveryKey` that is not `{ isSet: <bool> }` is a node that did not say: it is read, never refused, so one odd answer cannot take the whole of `Me` away.
    public init(from decoder: any Decoder) throws {
        let container = try? decoder.container(keyedBy: Keys.self)
        let isSet: Bool? = (try? container?.decodeIfPresent(Bool.self, forKey: .isSet)) ?? nil
        let madeAt: Instant? = (try? container?.decodeIfPresent(Instant.self, forKey: .madeAt)) ?? nil
        self.init(state: isSet.map { $0 ? .made : .notMade } ?? .notKnown, madeAt: madeAt)
    }
}

/// A recovery of an org, started with its recovery key, that waits for its 72 hours: until it takes effect, the root cancels
/// it by signing any version of the org. The node tells the owner of it, and the app shows it for as long as the node does.
public struct StartedRecovery: Decodable, Equatable, Sendable {
    /// When it takes effect on this node (an RFC 3339 time, kept as the node wrote it); absent when the node kept no record
    /// of when it took the start, so it does not take the finish either.
    public let takesEffectAt: String?
    /// The fingerprint of the root key the org moves to; absent when the root key stays.
    public let newRootKey: String?
    /// Whether it replaces the recovery key.
    public let replacesRecoveryKey: Bool

    private enum Keys: String, CodingKey { case takesEffectAt, newRootKey, replacesRecoveryKey }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        takesEffectAt = try container.decodeIfPresent(String.self, forKey: .takesEffectAt)
        newRootKey = try container.decodeIfPresent(String.self, forKey: .newRootKey)
        // The node leaves the flag out when it is false.
        replacesRecoveryKey = try container.decodeIfPresent(Bool.self, forKey: .replacesRecoveryKey) ?? false
    }
}

public struct TeamRef: Decodable, Equatable, Sendable {
    public enum Location: String, OpenWireEnum { case local, remote, unknown }

    public let id: String
    @Shown public private(set) var label: String
    public let location: Location
    /// The viewer's name in the team's runtime; absent when the team does not address them.
    public let viewer: String?
}

/// A source that pays for the account's agents, such as a subscription, with the usage windows that could be read.
public struct Funding: Decodable, Equatable, Sendable {
    public enum Kind: String, OpenWireEnum { case subscription, apiKey, unknown }

    public let id: String
    @Shown public private(set) var label: String
    public let kind: Kind
    public let windows: [UsageWindow]
    public let readAt: Instant?
}

public struct UsageWindow: Decodable, Equatable, Sendable {
    public enum Name: String, OpenWireEnum { case fiveHour, sevenDay, unknown }

    public let name: Name
    public let lengthHours: Int
    /// A rounded percent.
    public let utilization: Int
    public let resetsAt: Instant
    /// Where the node says the window is going (`GET /api/me`'s `funding`, `GET /api/funding`): the node's own, with its cut, so that no client holds one. `nil` when the node leaves it out
    /// (an earlier release, a window whose reset has passed, one with no length) and when what it says cannot be read.
    public let forecast: UsageForecast?

    private enum Keys: String, CodingKey { case name, lengthHours, utilization, resetsAt, forecast }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        name = try container.decode(Name.self, forKey: .name)
        lengthHours = try container.decode(Int.self, forKey: .lengthHours)
        utilization = try container.decode(Int.self, forKey: .utilization)
        resetsAt = try container.decode(Instant.self, forKey: .resetsAt)
        // A forecast that cannot be read is no forecast: the window is still read.
        forecast = (try? container.decodeIfPresent(UsageForecast.self, forKey: .forecast)) ?? nil
    }
}

/// What the node says of a window's pace (`docs/protocol.md`, "Where a window is going").
public struct UsageForecast: Decodable, Equatable, Sendable {
    public enum Status: String, OpenWireEnum { case unused, onPace, willRunOut, unknown }

    /// A rounded percent: where the window ends if the pace holds; it can pass 100. Only the use so far where `hasPace` is false.
    public let projectedAtReset: Int
    /// When the window is full at that pace; left out when it is full already or does not run out before its reset.
    public let fullAt: Instant?
    /// Whether `projectedAtReset` comes from a pace. `nil` when the node does not say, and then the client says neither.
    public let hasPace: Bool?
    public let status: Status
}

/// The member the node hosts that the viewer is, as the node says it (`Me.guest = { member, org }`). A field that is missing or is not
/// text is not read: it is still a guest.
public struct GuestRef: Decodable, Equatable, Sendable {
    public let member: String?
    public let org: String?

    private enum Keys: String, CodingKey { case member, org }

    public init(member: String?, org: String?) {
        self.member = member
        self.org = org
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        func text(_ key: Keys) -> String? {
            (try? container.decodeIfPresent(String.self, forKey: key)).flatMap { $0 }.flatMap { $0.isEmpty ? nil : $0 }
        }
        member = text(.member)
        org = text(.org)
    }
}

extension Me {
    /// `nil` when the node leaves `guest` out or says `null`; a guest otherwise, in whatever shape it is said.
    static func guest(in container: KeyedDecodingContainer<Keys>) -> GuestRef? {
        guard container.contains(.guest), (try? container.decodeNil(forKey: .guest)) != true else { return nil }
        return (try? container.decode(GuestRef.self, forKey: .guest)) ?? GuestRef(member: nil, org: nil)
    }
}

