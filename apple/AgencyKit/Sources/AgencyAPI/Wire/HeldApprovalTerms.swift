import AgencyProtocol
import Foundation

/// What `GET /api/orgs/<org>/root-changes/<id>/approval` answers, read strictly: the screen draws `change` and the digest the device signs is computed from the same value, so what
/// the owner is shown is what the approval names. The root's node digests every field it holds, so a field this app does not read is refused and never dropped, as are a null, a
/// kind this app does not word, and a change of another org than the terms'.
public struct HeldApprovalTerms: Decodable, Equatable, Sendable {
    public let org: String
    /// The org's root key.
    public let root: String
    /// The root's account.
    public let account: String
    /// The newest version's number and digest.
    public let after: Int
    public let afterDigest: String
    /// The least custody of a device that may approve the change.
    public let custody: Custody
    public let change: HeldChange

    private enum Field: String, CaseIterable { case org, root, account, after, afterDigest, custody, change }

    public init(from decoder: any Decoder) throws {
        let container = try StrictKey.container(of: decoder, knowing: Field.allCases.map(\.rawValue))
        func text(_ field: Field) throws -> String { try container.decode(String.self, forKey: StrictKey(field.rawValue)) }
        org = try text(.org)
        root = try text(.root)
        account = try text(.account)
        after = try container.decode(Int.self, forKey: StrictKey(Field.after.rawValue))
        afterDigest = try text(.afterDigest)
        custody = try HeldChange.custody(try text(.custody), at: decoder.codingPath)
        change = try container.decode(HeldChange.self, forKey: StrictKey(Field.change.rawValue))
        guard after >= 0, change.org == org else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "The terms name a change of another org, or no version."))
        }
    }
}

/// A held change as the root's node holds it, for an approval: its fields with the values exactly as the node wrote them. `json` is what the digest is made of, and a screen draws
/// `fields` (with `NodeLabel.shown`), so that there is one reading of the change.
public struct HeldChange: Decodable, Equatable, Sendable {
    /// The kinds a device may approve. Any other kind (a unit's change an agent signed, a new KPI, one a later node adds) is signed at the root's terminal only.
    public enum Kind: String, CaseIterable, Sendable {
        case addMember, addDevice, removeDevice, renameDevice, claimSeat, setAim, clearAim, setTarget, clearTarget, setUnitBudget, clearUnitBudget, setTalkCustody
    }

    /// The fields besides the handle, the org and the kind, in the order a screen lists them.
    public enum Field: String, CaseIterable, Sendable {
        case member, label, device, key, keyCustody, team, epic, kpi, replaces, unit, value, by, weeklyBudgetUsd, custody
    }

    public enum Value: Equatable, Sendable {
        case text(String)
        case number(Int)
        case texts([String])

        var json: JSONValue {
            switch self {
            case .text(let text): .string(text)
            case .number(let number): .integer(number)
            case .texts(let texts): .array(texts.map { .string($0) })
            }
        }
    }

    public struct Entry: Equatable, Sendable {
        public let field: Field
        public let value: Value
    }

    /// The change's handle.
    public let id: String
    public let org: String
    public let kind: Kind
    public let fields: [Entry]

    /// What the digest is computed from: every field, without the node's English words and when the change came (`held_change_text`).
    public var json: JSONValue {
        let named: [JSONValue.Member] = [.init("id", .string(id)), .init("org", .string(org)), .init("kind", .string(kind.rawValue))]
        return .object(named + fields.map { JSONValue.Member($0.field.rawValue, $0.value.json) })
    }

    /// The fields an approval does not bind: the node must give them, and nothing else of them is read.
    private static let unbound = ["what", "receivedAt"]

    public init(from decoder: any Decoder) throws {
        let container = try StrictKey.container(of: decoder, knowing: ["id", "org", "kind"] + Self.unbound + Field.allCases.map(\.rawValue))
        func text(_ name: String) throws -> String { try container.decode(String.self, forKey: StrictKey(name)) }
        for name in Self.unbound { _ = try text(name) }
        id = try text("id")
        org = try text("org")
        guard let kind = Kind(rawValue: try text("kind")) else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "A kind of change this app does not approve."))
        }
        self.kind = kind
        let entries = try Field.allCases.compactMap { field -> Entry? in
            let key = StrictKey(field.rawValue)
            return container.contains(key) ? Entry(field: field, value: try Self.value(of: field, in: container, at: key)) : nil
        }
        guard entries.contains(where: { $0.field == .member }) else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "The change names no member."))
        }
        fields = entries
    }

    private static func value(of field: Field, in container: KeyedDecodingContainer<StrictKey>, at key: StrictKey) throws -> Value {
        switch field {
        case .weeklyBudgetUsd:
            return .number(Int(clamping: try container.decode(UInt32.self, forKey: key)))
        case .custody:
            let words = try container.decode([String].self, forKey: key)
            return .texts(try words.map { try custody($0, at: container.codingPath).rawValue })
        case .keyCustody:
            return .text(try custody(try container.decode(String.self, forKey: key), at: container.codingPath).rawValue)
        case .member, .label, .device, .key, .team, .epic, .kpi, .replaces, .unit, .value, .by:
            return .text(try container.decode(String.self, forKey: key))
        }
    }

    /// A custody word this app knows: another one is refused, since what it lets sign cannot be said.
    static func custody(_ word: String, at path: [any CodingKey]) throws -> Custody {
        guard let custody = Custody(rawValue: word), custody != .unknown else {
            throw DecodingError.dataCorrupted(.init(codingPath: path, debugDescription: "A custody this app does not know."))
        }
        return custody
    }
}

/// The key of an object read strictly: any name, so that one the reader does not know is seen.
struct StrictKey: CodingKey {
    let stringValue: String
    var intValue: Int? { nil }

    init(_ name: String) { stringValue = name }
    init?(stringValue: String) { self.init(stringValue) }
    init?(intValue: Int) { nil }

    /// The object, refused when it holds a key that is not one of `names`.
    static func container(of decoder: any Decoder, knowing names: [String]) throws -> KeyedDecodingContainer<StrictKey> {
        let container = try decoder.container(keyedBy: StrictKey.self)
        guard container.allKeys.allSatisfy({ names.contains($0.stringValue) }) else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "A field this app does not read."))
        }
        return container
    }
}

/// An approval signed by one of the owner's devices, as the root's node takes it.
public struct SignedHeldApproval: Sendable {
    public let approval: HeldApproval
    /// The signature in standard base64.
    public let signature: String

    public init(approval: HeldApproval, signature: String) {
        self.approval = approval
        self.signature = signature
    }

    /// The signer is the device the approval names: the node refuses any other.
    var json: JSONValue {
        .object([.init("body", approval.json), .init("signer", .string(approval.device)), .init("signature", .string(signature))])
    }
}

/// The answer to an approval the root's node took: the version it signed the change in.
public struct HeldApproved: Decodable, Equatable, Sendable {
    public let org: String
    public let version: Int

    public init(org: String, version: Int) {
        self.org = org
        self.version = version
    }
}
