import AgencyProtocol
import Foundation

/// `GET /api/funding` (`docs/protocol.md`, "The owner's view"): the funding of every node the account works on, the home node first. It is read as the web reads it
/// (`web/src/pages/org-chart/ui/tabs/budget/fundingAnswers.ts`): an answer that contradicts itself (no home node, two, a node or a source twice, a window that is not its name's) is a failed
/// read, never a card the app made up.
public struct FundingOverview: Decodable, Equatable, Sendable {
    public let nodes: [NodeFunding]

    private enum Keys: String, CodingKey { case nodes }

    public init(nodes: [NodeFunding]) { self.nodes = nodes }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        nodes = try container.decode([NodeFunding].self, forKey: .nodes)
        guard nodes.filter(\.isHome).count == 1 else {
            throw DecodingError.dataCorruptedError(forKey: .nodes, in: container, debugDescription: "not one home node")
        }
        guard Set(nodes.map(\.origin)).count == nodes.count else {
            throw DecodingError.dataCorruptedError(forKey: .nodes, in: container, debugDescription: "a node twice")
        }
    }
}

/// One node and what the home node could read of its funding.
public struct NodeFunding: Decodable, Equatable, Sendable, Identifiable {
    public enum State: Equatable, Sendable {
        /// The node answered, with its sources (possibly none).
        case read(sources: [FundingSource])
        /// The node does not show its funding to this account.
        case notShown
        /// The node does not offer the read; `release` is the release it names.
        case notOffered(release: String)
        /// There is nothing to show: the home node's own fixed words say why.
        case unreachable(reason: String)
    }

    /// The node's origin, which is its identity.
    public let origin: String
    /// The home node's own name for it, never what the node says of itself.
    @Shown public private(set) var label: String
    public let isHome: Bool
    public let state: State

    public var id: String { origin }

    private enum Keys: String, CodingKey { case node, isHome, state, sources, release, reason }
    private enum NodeKeys: String, CodingKey { case origin, label }

    public init(origin: String, label: String, isHome: Bool, state: State) {
        self.origin = origin
        self.label = label
        self.isHome = isHome
        self.state = state
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        let node = try container.nestedContainer(keyedBy: NodeKeys.self, forKey: .node)
        origin = try FundingText.required(node, .origin)
        label = try FundingText.required(node, .label)
        isHome = try container.decode(Bool.self, forKey: .isHome)
        switch try container.decode(String.self, forKey: .state) {
        case "read":
            let sources = try container.decode([FundingSource].self, forKey: .sources)
            guard Set(sources.map(\.id)).count == sources.count else {
                throw DecodingError.dataCorruptedError(forKey: .sources, in: container, debugDescription: "a source twice")
            }
            state = .read(sources: sources)
        case "notShown": state = .notShown
        case "notOffered": state = .notOffered(release: try FundingText.shown(container, .release))
        case "unreachable": state = .unreachable(reason: try FundingText.shown(container, .reason))
        default: throw DecodingError.dataCorruptedError(forKey: .state, in: container, debugDescription: "a state this app does not know")
        }
    }
}

/// A source that pays for agents, as one node reads it: a subscription with its usage windows, as the cards draw it.
public struct FundingSource: Decodable, Equatable, Sendable, Identifiable {
    /// The same source as another node's, as the home node says it (`sameAs`): the node's word, which the app never checks.
    public struct Same: Decodable, Equatable, Sendable {
        public let origin: String
        public let source: String

        public init(origin: String, source: String) {
            self.origin = origin
            self.source = source
        }
    }

    public let id: String
    @Shown public private(set) var label: String
    public let kind: Funding.Kind
    public let windows: [UsageWindow]
    public let readAt: Instant?
    public let sameAs: [Same]

    private enum Keys: String, CodingKey { case id, label, kind, windows, readAt, sameAs }

    public init(id: String, label: String, kind: Funding.Kind, windows: [UsageWindow], readAt: Instant? = nil, sameAs: [Same] = []) {
        self.id = id
        self.label = label
        self.kind = kind
        self.windows = windows
        self.readAt = readAt
        self.sameAs = sameAs
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        id = try FundingText.required(container, .id)
        label = try FundingText.required(container, .label)
        kind = try container.decode(Funding.Kind.self, forKey: .kind)
        windows = try container.decode([UsageWindow].self, forKey: .windows)
        readAt = try container.decodeIfPresent(Instant.self, forKey: .readAt)
        sameAs = try container.decode([Same].self, forKey: .sameAs)
        guard kind != .unknown, Self.hasOnlyOwnWindows(windows), Set(windows.map(\.name.rawValue)).count == windows.count else {
            throw DecodingError.dataCorruptedError(forKey: .windows, in: container, debugDescription: "a source or a window this app cannot read")
        }
    }

    /// Each window is one of the two the protocol names, of that name's length, and used to at most 1000 percent.
    private static func hasOnlyOwnWindows(_ windows: [UsageWindow]) -> Bool {
        windows.allSatisfy { window in
            switch window.name {
            case .sevenDay: window.lengthHours == 168 && (0...1000).contains(window.utilization)
            case .fiveHour: window.lengthHours == 5 && (0...1000).contains(window.utilization)
            case .unknown: false
            }
        }
    }
}

extension FundingSource.Same {
    private enum Keys: String, CodingKey { case origin, source }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        origin = try FundingText.required(container, .origin)
        source = try FundingText.required(container, .source)
    }
}

/// Where the home node's sources stand against the line to watch: `sevenDayThreshold` percent of the weekly window (1 to 100).
public struct SourceThreshold: Decodable, Equatable, Sendable {
    public let source: String
    public let sevenDayThreshold: Int

    public init(source: String, sevenDayThreshold: Int) {
        self.source = source
        self.sevenDayThreshold = sevenDayThreshold
    }
}

/// What the 予算 tab reads of `GET /api/orgs/<org>/progress`: the funding of every node, and the thresholds of the home node's sources. The rest of the progress answer is not read.
public struct OrgFunding: Decodable, Equatable, Sendable {
    public let funding: FundingOverview
    public let thresholds: [SourceThreshold]

    private enum Keys: String, CodingKey { case funding, thresholds }

    public init(funding: FundingOverview, thresholds: [SourceThreshold]) {
        self.funding = funding
        self.thresholds = thresholds
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        funding = try container.decode(FundingOverview.self, forKey: .funding)
        thresholds = try container.decode([SourceThreshold].self, forKey: .thresholds)
        guard thresholds.allSatisfy({ (1...100).contains($0.sevenDayThreshold) }), Set(thresholds.map(\.source)).count == thresholds.count else {
            throw DecodingError.dataCorruptedError(forKey: .thresholds, in: container, debugDescription: "a threshold out of range, or a source twice")
        }
    }
}

private enum FundingText {
    /// A text the node must give, for showing: its hidden characters are `?` from the moment it is decoded.
    static func shown<Key: CodingKey>(_ container: KeyedDecodingContainer<Key>, _ key: Key) throws -> String {
        NodeLabel.shown(try required(container, key))
    }

    /// A text the node must give: present and not empty.
    static func required<Key: CodingKey>(_ container: KeyedDecodingContainer<Key>, _ key: Key) throws -> String {
        let text = try container.decode(String.self, forKey: key)
        guard !text.isEmpty else { throw DecodingError.dataCorruptedError(forKey: key, in: container, debugDescription: "empty") }
        return text
    }
}
