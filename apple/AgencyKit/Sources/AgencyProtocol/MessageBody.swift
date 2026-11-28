import Foundation

public enum MessageError: Error, Equatable, Sendable {
    case malformedID(field: String)
    /// The agent's `talkWith` is not one URL path segment that no parser resolves.
    case malformedTarget
    case malformedReply
    case malformedTime
    /// Nothing but white space.
    case empty
    /// The words still have white space around them: they are signed as they are, so they are trimmed first.
    case notTrimmed
    case textTooLong
    /// A control character other than a line feed and a tab, or one that hides or reorders text.
    case hiddenCharacter
}

/// A message from the owner to an agent of a team: the body a device signs (`signedText(kind: .message, ...)`) and the team's node takes
/// (`POST /api/orgs/<org>/teams/<team>/messages`). It is no decision and no envelope: its own kind line keeps a signature for one from passing
/// for the other. The words are trimmed once, before they are signed, and checked as the node and the harness check them, so that nothing
/// that is signed is refused later (`testdata/conversation-text.json` is the shared set of texts both sides take and refuse).
public struct MessageBody: Codable, Equatable, Sendable {
    public static let maxTextLength = 4000

    public let id: String
    public let org: String
    public let team: String
    /// The agent's `talkWith`, as the team's runtime gave it: never built from a name.
    public let to: String
    public let text: String
    /// The reply this message answers: a hint for the agent and the screen, which grants nothing.
    public let inReplyTo: String?
    public let account: String
    public let at: String

    public init(id: String, org: String, team: String, to: String, text: String, inReplyTo: String? = nil, account: String, at: String) {
        self.id = id
        self.org = org
        self.team = team
        self.to = to
        self.text = text
        self.inReplyTo = inReplyTo
        self.account = account
        self.at = at
    }

    /// Two bodies are the same only when every field is, and the words by their Unicode scalars: Swift's `String ==` takes canonically equivalent strings
    /// (a composed and a decomposed é) as equal, but a signature is over the bytes, so a text that differs in them is another message.
    public static func == (left: MessageBody, right: MessageBody) -> Bool {
        left.id == right.id && left.org == right.org && left.team == right.team && left.to == right.to
            && isIdentical(left.text, right.text) && left.inReplyTo == right.inReplyTo && left.account == right.account && left.at == right.at
    }

    /// Whether two texts are the same scalar for scalar: what the signature covers, and never `String ==`, which treats canonically equivalent texts as equal.
    public static func isIdentical(_ left: String, _ right: String) -> Bool {
        left.unicodeScalars.elementsEqual(right.unicodeScalars)
    }

    /// The body that is signed and sent: exactly its fields, and none for an absent reply.
    public var json: JSONValue {
        var members: [JSONValue.Member] = [
            .init("id", .string(id)), .init("org", .string(org)), .init("team", .string(team)),
            .init("to", .string(to)), .init("text", .string(text)),
        ]
        if let inReplyTo { members.append(.init("inReplyTo", .string(inReplyTo))) }
        members.append(.init("account", .string(account)))
        members.append(.init("at", .string(at)))
        return .object(members)
    }

    /// The shape the node requires, checked before the owner is asked for Face ID. The node checks it again, and also the signature,
    /// that the writer owns the team, and the time (a message is good for an hour).
    public func validate() throws {
        guard DecisionEnvelope.isEnvelopeID(id) else { throw MessageError.malformedID(field: "id") }
        for (field, value) in [("org", org), ("team", team), ("account", account)] where !DecisionEnvelope.isID(value) {
            throw MessageError.malformedID(field: field)
        }
        guard Self.isTalkWith(to) else { throw MessageError.malformedTarget }
        if let inReplyTo, !Self.isReplyID(inReplyTo) { throw MessageError.malformedReply }
        // The node takes only a time in UTC ending in `Z`: `Timestamp.date(from:)` also reads an offset (`+09:00`) and a lower-case `z`, which the node refuses.
        guard at.hasSuffix("Z"), Timestamp.date(from: at) != nil else { throw MessageError.malformedTime }
        if let problem = Self.problem(in: text) { throw problem }
        guard Self.isIdentical(text, Self.trimmed(text)) else { throw MessageError.notTrimmed }
    }

    /// What is wrong with a text as a message's words, or nothing. A control character other than a line feed and a tab, and a character
    /// that hides or reorders text, is refused: the text goes into an agent's session, where one could change what it reads or what the
    /// terminal does. The check is on the text as it is written, trimmed; callers trim first (`trimmed`).
    public static func problem(in text: String) -> MessageError? {
        if text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return .empty }
        let trimmed = trimmed(text)
        if trimmed.unicodeScalars.count > maxTextLength { return .textTooLong }
        for scalar in trimmed.unicodeScalars where scalar.value != 0x09 && scalar.value != 0x0A && NodeLabel.isHidden(scalar) {
            return .hiddenCharacter
        }
        return nil
    }

    /// The words as they are signed: without the white space around them.
    public static func trimmed(_ text: String) -> String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// `[A-Za-z0-9][A-Za-z0-9_-]{0,119}`: one URL path segment that no parser resolves (no `.`, so never `.` or `..`).
    public static func isTalkWith(_ value: String) -> Bool {
        let bytes = Array(value.utf8)
        func isAlphanumeric(_ byte: UInt8) -> Bool { (48...57).contains(byte) || (65...90).contains(byte) || (97...122).contains(byte) }
        return (1...120).contains(bytes.count) && isAlphanumeric(bytes[0]) && bytes.allSatisfy { isAlphanumeric($0) || $0 == 95 || $0 == 45 }
    }

    /// A reply's id: 1 to 64 characters of `a-z`, `0-9` and `-`.
    public static func isReplyID(_ value: String) -> Bool {
        let bytes = Array(value.utf8)
        return (1...64).contains(bytes.count) && bytes.allSatisfy { (97...122).contains($0) || (48...57).contains($0) || $0 == 45 }
    }
}
