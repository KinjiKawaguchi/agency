import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/history`: the versions of the org this node keeps, oldest first, at most the limit asked for. The owner's alone (403 for anyone else, 404 from a node that does
/// not serve it).
public struct OrgHistoryAnswer: Decodable, Equatable, Sendable {
    public let entries: [HistoryEntry]
    /// Versions after the last entry were left out because of the limit: ask again after its version. The node leaves it out when false.
    public let hasMore: Bool

    public init(entries: [HistoryEntry], hasMore: Bool = false) {
        self.entries = entries
        self.hasMore = hasMore
    }

    private enum Keys: String, CodingKey { case entries, more }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        entries = try container.decode([HistoryEntry].self, forKey: .entries)
        hasMore = try container.decodeIfPresent(Bool.self, forKey: .more) ?? false
    }
}

/// One version of the org as the history shows it. What a version has no word for (the agent's note) is not read here.
public struct HistoryEntry: Decodable, Equatable, Sendable, Identifiable {
    /// Whether a version's signature was checked, and what it showed. These are the three the node says: a word that is none of them is not read as one (no answer is drawn with a
    /// signature the app cannot name), so the whole answer is refused, as the web's is.
    public enum Signature: String, Decodable, Sendable { case valid, invalid, notChecked }

    public let version: Int
    /// When the root signed it (an RFC 3339 time as the node wrote it); absent for a version this node does not keep.
    public let at: String?
    public let signature: Signature?
    /// Whose key signed it, in the node's own line (an agent's key says the agent and its unit, a unit's key the person and the unit, the root's and the recovery key which they are), as the node gave it.
    @ShownIfPresent public private(set) var signedBy: String?
    /// The unit and the agent whose key signed it, when it was not the root's.
    @ShownIfPresent public private(set) var unit: String?
    @ShownIfPresent public private(set) var agent: String?
    /// Whether it follows the version just before it; `false` is a fork of the org's history, and it is absent when that version is not kept here.
    public let follows: Bool?
    /// The version its changes are counted from, when that is not the one just before it.
    public let comparedWith: Int?
    /// What it changed, in words, from the version it is compared with: each line is shown without the characters that can reorder the line it is drawn in.
    @ShownList public private(set) var changes: [String]
    /// Whether this node keeps the version: one it does not keep is listed, so that a gap is never silent.
    public let isKept: Bool

    public var id: Int { version }

    private enum Keys: String, CodingKey { case version, at, signature, signedBy, unit, agent, follows, comparedWith, changes, isKept }

    /// The signer, the unit and the agent are text when the node gives them: one it gives empty is not a signer, and the whole answer is refused, as the web's is, so that no line
    /// says whose key signed a version with nothing after it. The node gives the signer exactly when the signature is valid, so a valid signature with none is refused as well: no
    /// version is drawn as valid without saying whose key signed it.
    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        version = try container.decode(Int.self, forKey: .version)
        at = try container.decodeIfPresent(String.self, forKey: .at)
        let checked = try container.decodeIfPresent(Signature.self, forKey: .signature)
        let signer = try Self.named(container, .signedBy)
        guard checked != .valid || signer.wrappedValue != nil else {
            throw DecodingError.dataCorruptedError(forKey: .signedBy, in: container, debugDescription: "a valid signature names its signer")
        }
        signature = checked
        _signedBy = signer
        _unit = try Self.named(container, .unit)
        _agent = try Self.named(container, .agent)
        follows = try container.decodeIfPresent(Bool.self, forKey: .follows)
        comparedWith = try container.decodeIfPresent(Int.self, forKey: .comparedWith)
        _changes = try container.decode(ShownList.self, forKey: .changes)
        isKept = try container.decode(Bool.self, forKey: .isKept)
    }

    private static func named(_ container: KeyedDecodingContainer<Keys>, _ key: Keys) throws -> ShownIfPresent {
        let field = try container.decode(ShownIfPresent.self, forKey: key)
        guard field.wrappedValue != "" else {
            throw DecodingError.dataCorruptedError(forKey: key, in: container, debugDescription: "empty")
        }
        return field
    }

    public init(version: Int, at: String? = nil, signature: Signature? = nil, signedBy: String? = nil, unit: String? = nil, agent: String? = nil, follows: Bool? = nil, comparedWith: Int? = nil, changes: [String] = [], isKept: Bool = true) {
        self.version = version
        self.at = at
        self.signature = signature
        self.signedBy = signedBy
        self.unit = unit
        self.agent = agent
        self.follows = follows
        self.comparedWith = comparedWith
        self.changes = changes
        self.isKept = isKept
    }
}
