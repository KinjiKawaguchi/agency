import Foundation

public enum HeldApprovalError: Error, Equatable, Sendable {
    case malformedID(field: String)
    case malformedDigest(field: String)
    case malformedKey
    case malformedOnce
    case malformedHandle
    /// A time that is not one, or an approval that does not end after it is made and within `HeldApproval.life`.
    case malformedTime
}

/// An owner device's approval of one change the root's node holds for the root key (`docs/protocol.md`, "An approval of a held change"). The device signs it under a kind line of
/// its own (`signedText(kind: .heldApproval, ...)`), and the root's node then signs that change, and no other, with the root key.
public struct HeldApproval: Equatable, Sendable {
    /// How long an approval is good for: the node refuses one that lives longer (`MOST_APPROVAL_SECONDS`).
    public static let life: TimeInterval = 600

    public let org: String
    /// The org's root key, as the protocol writes a key.
    public let root: String
    /// The root's account.
    public let account: String
    /// The approving device's id in the org; the signer of the signed document too.
    public let device: String
    /// The held change's handle.
    public let handle: String
    /// The digest of the held change's fields (`changeDigest(of:)`), computed here from the fields shown.
    public let change: String
    /// The newest version's number and digest: the change is signed as the version after it.
    public let after: Int
    public let afterDigest: String
    /// 16 random bytes as 32 lowercase hex characters: the node takes an approval once.
    public let once: String
    public let at: String
    public let ends: String

    public init(
        org: String, root: String, account: String, device: String, handle: String, change: String, after: Int, afterDigest: String, once: String, at: String, ends: String
    ) {
        self.org = org
        self.root = root
        self.account = account
        self.device = device
        self.handle = handle
        self.change = change
        self.after = after
        self.afterDigest = afterDigest
        self.once = once
        self.at = at
        self.ends = ends
    }

    /// The body that is signed and sent.
    public var json: JSONValue {
        .object([
            .init("org", .string(org)), .init("root", .string(root)), .init("account", .string(account)), .init("device", .string(device)),
            .init("handle", .string(handle)), .init("change", .string(change)), .init("after", .integer(after)), .init("afterDigest", .string(afterDigest)),
            .init("once", .string(once)), .init("at", .string(at)), .init("ends", .string(ends)),
        ])
    }

    /// The shape the node requires, checked before anyone is asked for Face ID.
    public func validate() throws {
        for (field, value) in [("org", org), ("account", account), ("device", device)] where !DecisionEnvelope.isID(value) {
            throw HeldApprovalError.malformedID(field: field)
        }
        guard (try? DevicePublicKey(string: root)) != nil else { throw HeldApprovalError.malformedKey }
        guard !handle.isEmpty else { throw HeldApprovalError.malformedHandle }
        for (field, value) in [("change", change), ("afterDigest", afterDigest)] where !Self.isLowercaseHex(value, count: 64) {
            throw HeldApprovalError.malformedDigest(field: field)
        }
        guard Self.isLowercaseHex(once, count: 32) else { throw HeldApprovalError.malformedOnce }
        guard let made = Timestamp.date(from: at), let ended = Timestamp.date(from: ends) else { throw HeldApprovalError.malformedTime }
        let lived = ended.timeIntervalSince(made)
        guard lived > 0, lived <= Self.life else { throw HeldApprovalError.malformedTime }
    }

    /// The hex SHA-256 of the canonical text of a held change's fields (`held_change_digest`): what the approval names the change by.
    public static func changeDigest(of fields: JSONValue) throws -> String {
        hex(Sha256.digest(Data(try CanonicalJSON.encode(fields).utf8)))
    }

    /// 16 random bytes as the approval writes them.
    public static func makeOnce(randomBytes: [UInt8]) -> String { hex(randomBytes) }

    private static func hex(_ bytes: some Sequence<UInt8>) -> String {
        bytes.map { ($0 < 0x10 ? "0" : "") + String($0, radix: 16) }.joined()
    }

    private static func isLowercaseHex(_ text: String, count: Int) -> Bool {
        text.utf8.count == count && text.utf8.allSatisfy { (0x30...0x39).contains($0) || (0x61...0x66).contains($0) }
    }
}
