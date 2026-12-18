import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/convergence` (`docs/protocol.md`, "Convergence"): the newest version of the org's definition that any node holds, and for each node which version it holds, or why
/// that is not known, and how far each of its teams is. The node worked all of it out, lateness included: the app works out nothing. It is read as the web reads it
/// (`web/src/api/convergenceAnswers.ts`): an answer that is not what the route promises is a failed read, never a version the app made up.
public struct OrgConvergence: Decodable, Equatable, Sendable {
    /// The largest whole number a version can be: the web reads a JSON number as a safe integer, and so does this.
    public static let largestVersion = 9_007_199_254_740_991

    public let org: String
    public let newest: NewestVersion
    /// The home node first, then the others by origin, as the node gave them.
    public let nodes: [ConvergenceNode]

    public init(org: String, newest: NewestVersion, nodes: [ConvergenceNode]) {
        self.org = org
        self.newest = newest
        self.nodes = nodes
    }
}

/// The newest version any node answered with, and when the first node held it; `since` is `nil` when none of them said.
public struct NewestVersion: Decodable, Equatable, Sendable {
    public let version: Int
    public let since: Instant?

    public init(version: Int, since: Instant? = nil) {
        self.version = version
        self.since = since
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        version = try ConvergenceVersion.read(container, .version)
        since = try container.decodeIfPresent(Instant.self, forKey: .since)
    }

    private enum Keys: String, CodingKey { case version, since }
}

/// A node as the home node knows it: its origin and label are its own records, made printable; what is known of its version follows.
public struct ConvergenceNode: Decodable, Equatable, Sendable {
    public enum State: Equatable, Sendable {
        /// The node answered. `isLate` is the node's word; `tookAt` is `nil` when the node kept no note.
        case read(version: Int, tookAt: Instant?, isLate: Bool, teams: [TeamConvergence])
        /// There is none: `reason` is one printable line of the sentence the node wrote, drawn only for a `code` the app does not know.
        case unreachable(reason: String, code: ReasonCode)
        /// The node's release does not give the read.
        case notOffered(release: String)
    }

    public let origin: String
    public let label: String
    public let isHome: Bool
    public let state: State

    public init(origin: String, label: String, isHome: Bool, state: State) {
        self.origin = origin
        self.label = label
        self.isHome = isHome
        self.state = state
    }

    private enum Keys: String, CodingKey { case node, isHome, state, version, tookAt, isLate, teams, reason, code, release }
    private enum NodeKeys: String, CodingKey { case origin, label }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        let node = try container.nestedContainer(keyedBy: NodeKeys.self, forKey: .node)
        origin = try ConvergenceText.printable(node, .origin)
        label = try ConvergenceText.printable(node, .label)
        isHome = try container.decode(Bool.self, forKey: .isHome)
        switch try container.decode(String.self, forKey: .state) {
        case "read":
            state = .read(
                version: try ConvergenceVersion.read(container, .version), tookAt: try container.decodeIfPresent(Instant.self, forKey: .tookAt),
                isLate: try container.decode(Bool.self, forKey: .isLate), teams: try container.decode([TeamConvergence].self, forKey: .teams)
            )
        case "unreachable":
            let reason = try container.decode(String.self, forKey: .reason)
            guard !reason.isEmpty else { throw DecodingError.dataCorruptedError(forKey: .reason, in: container, debugDescription: "no reason") }
            // A reason with a code the node did not write is not what the route promises: the code is how the app says it.
            state = .unreachable(reason: ConvergenceText.line(reason), code: try container.decode(ReasonCode.self, forKey: .code))
        case "notOffered":
            state = .notOffered(release: try ConvergenceText.printable(container, .release))
        default:
            throw DecodingError.dataCorruptedError(forKey: .state, in: container, debugDescription: "a node in a state this route does not have")
        }
    }
}

/// One team on a node, and how far its runtime is.
public struct TeamConvergence: Decodable, Equatable, Sendable {
    public enum State: Equatable, Sendable {
        /// `applied` is the version the runtime said it applied; `nil` while it has said none.
        case running(applied: Int?)
        case notStarted
        case notConfigured
        /// A state a newer node writes: read, never drawn.
        case unknown
    }

    public let team: String
    public let state: State

    public init(team: String, state: State) {
        self.team = team
        self.state = state
    }

    private enum Keys: String, CodingKey { case team, state, applied }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        team = try container.decode(String.self, forKey: .team)
        guard IdForm.isValid(team) else { throw DecodingError.dataCorruptedError(forKey: .team, in: container, debugDescription: "a team whose name is not an id") }
        switch try container.decode(String.self, forKey: .state) {
        case "running": state = .running(applied: container.contains(.applied) ? try ConvergenceVersion.read(container, .applied) : nil)
        case "notStarted": state = .notStarted
        case "notConfigured": state = .notConfigured
        default: state = .unknown
        }
    }
}

enum ConvergenceVersion {
    /// A version of the definition: a whole number, from 0 to the largest the web reads.
    static func read<Key: CodingKey>(_ container: KeyedDecodingContainer<Key>, _ key: Key) throws -> Int {
        let version = try container.decode(Int.self, forKey: key)
        guard (0...OrgConvergence.largestVersion).contains(version) else {
            throw DecodingError.dataCorruptedError(forKey: key, in: container, debugDescription: "not a version")
        }
        return version
    }
}

enum ConvergenceText {
    /// How many characters of a sentence another node wrote are drawn; the rest is an ellipsis.
    static let mostCharacters = 200

    /// A text the node's own records give, which is not empty and is made printable (a character that hides or reorders text is a `?`).
    static func printable<Key: CodingKey>(_ container: KeyedDecodingContainer<Key>, _ key: Key) throws -> String {
        let text = try container.decode(String.self, forKey: key)
        guard !text.isEmpty else { throw DecodingError.dataCorruptedError(forKey: key, in: container, debugDescription: "empty") }
        return NodeLabel.shown(text)
    }

    /// A sentence another node wrote, as one printable line of at most `mostCharacters` characters, as a person counts them, then an ellipsis: a long or odd sentence of a peer cannot take the screen.
    static func line(_ text: String) -> String {
        let oneLine = NodeLabel.shownText(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
        guard oneLine.count > mostCharacters else { return oneLine }
        return oneLine.prefix(mostCharacters).trimmingCharacters(in: .whitespaces) + "…"
    }
}
