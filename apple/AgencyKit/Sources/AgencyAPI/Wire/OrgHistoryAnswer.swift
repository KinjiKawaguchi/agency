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

/// One version of the org as the history shows it. What a version has no word for (the unit that signed it, the agent's note) is not read here.
public struct HistoryEntry: Decodable, Equatable, Sendable, Identifiable {
    /// Whether a version's signature was checked, and what it showed.
    public enum Signature: String, OpenWireEnum { case valid, invalid, notChecked, unknown }

    public let version: Int
    /// When the root signed it (an RFC 3339 time as the node wrote it); absent for a version this node does not keep.
    public let at: String?
    public let signature: Signature?
    /// Whether it follows the version just before it; `false` is a fork of the org's history, and it is absent when that version is not kept here.
    public let follows: Bool?
    /// The version its changes are counted from, when that is not the one just before it.
    public let comparedWith: Int?
    /// What it changed, in words, from the version it is compared with: each line is shown without the characters that can reorder the line it is drawn in.
    @ShownList public private(set) var changes: [String]
    /// Whether this node keeps the version: one it does not keep is listed, so that a gap is never silent.
    public let isKept: Bool

    public var id: Int { version }

    public init(version: Int, at: String? = nil, signature: Signature? = nil, follows: Bool? = nil, comparedWith: Int? = nil, changes: [String] = [], isKept: Bool = true) {
        self.version = version
        self.at = at
        self.signature = signature
        self.follows = follows
        self.comparedWith = comparedWith
        self.changes = changes
        self.isKept = isKept
    }
}
