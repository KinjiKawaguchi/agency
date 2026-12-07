import Foundation

public enum EnvelopeError: Error, Equatable, Sendable {
    case malformedID(field: String)
    case malformedTarget
    case malformedChoice
    case malformedTime
    case textTooLong
    /// Neither a choice nor an answer text.
    case empty
    /// A kind of envelope this app does not know how to make.
    case unknownKind
    /// A `prioritize` whose choice is none of the six words, or that has a text.
    case malformedPriority
    /// A `createTicket` whose title, once trimmed, is empty, is longer than a ticket's title may be, or holds a line break or a character that hides or reorders text.
    case malformedTitle
}

/// A decision envelope: one answer to a request, one decision on a board item, or the owner's priority for a ticket.
/// A device key signs it (`signedText(kind: .envelope, ...)`) and the team's node applies it.
///
/// A comment is an answer with text and no choice: the team gets the message and nothing is decided.
///
/// A `prioritize` answers no request: its `target` is the ticket's `prioritizeWith`, its `choice` one of
/// `priorityChoices` (`none` clears the ticket's own priority) and its text is empty.
///
/// A `createTicket` answers no request either: its `target` is the `createWith` of the team or of an epic, its text the new ticket's title and
/// its choice, when there is one, the ticket's own priority (one of `newTicketPriorities`; `none` is no choice here).
public struct DecisionEnvelope: Equatable, Sendable {
    public enum Kind: String, OpenWireEnum {
        /// Answers a request (`target` is the request id).
        case answer
        /// Decides a board item that waits for a decision (`target` is the item's reference).
        case judge
        /// Sets or clears a ticket's priority (`target` is the ticket's `prioritizeWith`, `choice` a priority word).
        case prioritize
        /// Makes a ticket on a team's board (`target` is a `createWith` of the team or of one of its epics, `text` the title, `choice` a priority or none).
        case createTicket
        /// A kind a node names that this app does not know. It is read, so that the list around it still reads, and it is never
        /// signed: `validate()` refuses it.
        case unknown
    }

    /// The choices of a `prioritize`: the five priorities of a ticket, and `none` to clear its own.
    public static let priorityChoices = ["highest", "high", "medium", "low", "deferred", "none"]

    /// The priorities a new ticket may be given: the five words, and not `none`, since a new ticket has no priority to clear.
    public static let newTicketPriorities = ["highest", "high", "medium", "low", "deferred"]

    /// The longest title of a new ticket, in characters (Unicode scalars, as the node counts them), once trimmed.
    public static let maxTicketTitleLength = 200

    public static let maxTextLength = 4000
    public static let maxChoiceLength = 20

    public let id: String
    public let kind: Kind
    public let org: String
    public let team: String
    public let target: String
    public let text: String
    public let choice: String?
    public let account: String
    public let at: String

    public init(
        id: String, kind: Kind, org: String, team: String, target: String,
        text: String, choice: String?, account: String, at: String
    ) {
        self.id = id
        self.kind = kind
        self.org = org
        self.team = team
        self.target = target
        self.text = text
        self.choice = choice
        self.account = account
        self.at = at
    }

    /// The body that is signed and sent. `text` is always there, empty when only a choice is made.
    public var json: JSONValue {
        var payload: [JSONValue.Member] = [.init("text", .string(text))]
        if let choice { payload.append(.init("choice", .string(choice))) }
        return .object([
            .init("id", .string(id)), .init("kind", .string(kind.rawValue)),
            .init("org", .string(org)), .init("team", .string(team)),
            .init("target", .string(target)), .init("payload", .object(payload)),
            .init("account", .string(account)), .init("at", .string(at)),
        ])
    }

    /// The shape the node requires, checked before the owner is asked for Face ID. The node checks it
    /// again, and also the signature, membership and time.
    public func validate() throws {
        guard kind != .unknown else { throw EnvelopeError.unknownKind }
        guard Self.isEnvelopeID(id) else { throw EnvelopeError.malformedID(field: "id") }
        for (field, value) in [("org", org), ("team", team), ("account", account)] where !Self.isID(value) {
            throw EnvelopeError.malformedID(field: field)
        }
        guard Self.isTarget(target) else { throw EnvelopeError.malformedTarget }
        switch kind {
        case .prioritize: try validatePriority()
        case .createTicket: try validateCreateTicket()
        default: try validateAnswer()
        }
    }

    /// A new ticket's title, once trimmed, is 1 to 200 characters with none that hides or reorders text (a line break is one), and its priority, when it has one, is
    /// one of the five words.
    private func validateCreateTicket() throws {
        let title = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty, title.unicodeScalars.count <= Self.maxTicketTitleLength, !NodeLabel.hasHidden(title) else { throw EnvelopeError.malformedTitle }
        if let choice, !choice.isEmpty, !Self.newTicketPriorities.contains(choice) { throw EnvelopeError.malformedPriority }
        try requireTime()
    }

    /// A priority is one of the six words and no text: it has no comment and no free answer.
    private func validatePriority() throws {
        guard let choice, Self.priorityChoices.contains(choice), text.isEmpty else { throw EnvelopeError.malformedPriority }
        try requireTime()
    }

    /// The payload of an answer or a judgment: a text, a choice, or both.
    private func validateAnswer() throws {
        guard text.unicodeScalars.count <= Self.maxTextLength else { throw EnvelopeError.textTooLong }
        if let choice, choice.isEmpty || choice.unicodeScalars.count > Self.maxChoiceLength {
            throw EnvelopeError.malformedChoice
        }
        try requireTime()
        let hasText = !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        guard hasText || choice != nil else { throw EnvelopeError.empty }
    }

    private func requireTime() throws {
        guard Timestamp.date(from: at) != nil else { throw EnvelopeError.malformedTime }
    }

    /// `[a-z0-9][a-z0-9-]{0,39}`
    static func isID(_ value: String) -> Bool {
        let bytes = Array(value.utf8)
        func isHead(_ byte: UInt8) -> Bool { (97...122).contains(byte) || (48...57).contains(byte) }
        return (1...40).contains(bytes.count) && isHead(bytes[0]) && bytes.allSatisfy { isHead($0) || $0 == 45 }
    }

    /// 16 random bytes as 32 lowercase hex characters.
    static func isEnvelopeID(_ value: String) -> Bool {
        value.utf8.count == 32 && value.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }
    }

    /// 1 to 120 characters of letters, digits and `._#-`.
    public static func isTarget(_ value: String) -> Bool {
        let bytes = Array(value.utf8)
        return (1...120).contains(bytes.count) && bytes.allSatisfy {
            (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0) || [46, 95, 35, 45].contains($0)
        }
    }

    /// A new envelope id from 16 bytes of randomness.
    public static func makeID(randomBytes: [UInt8]) -> String? {
        randomBytes.count == 16 ? randomBytes.map { String(format: "%02x", $0) }.joined() : nil
    }
}
