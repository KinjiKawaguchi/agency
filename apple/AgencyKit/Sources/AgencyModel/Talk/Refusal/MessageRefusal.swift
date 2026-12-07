import Foundation

/// What the team's node refused a message to an agent for, from the words its home node repeats (`crates/agency-core/src/conversations/refusal.rs`, `in_own_words`): a
/// closed list, so a refusal has a kind, and anything that is not on the list is the team node's own, with no reason given. `RefusalWordsTests` reads that file, so that a
/// sentence the node adds or changes fails there until this type has a line for it.
public enum MessageRefusal: Equatable, Sendable {
    /// The key of this device is not kept as the team takes.
    case custody
    /// The message was too old, or too far ahead of the node's clock; also the node's state of a message it let expire.
    case expired
    case takesNone
    case ownerOnly
    case noAgent
    /// The team's runtime refused it, with the reason word it gave when that is one of the protocol's and has no line of its own.
    case runtime(RuntimeReason?)
    /// Any other refusal, and one the node gave no word for.
    case node

    /// The reasons a runtime gives that have no line of their own: custody, owner and expired are said as the kinds they are.
    public enum RuntimeReason: String, CaseIterable, Sendable {
        case signature, device, definition, malformed
    }

    /// The node's sentences, as the node writes them.
    enum Said {
        static let notFresh = "the message expired, or its time is too far ahead"
        static let takesNone = "this team takes no messages now"
        static let custody = "this device cannot write to agents: its key is not kept as this team takes"
        static let ownerOnly = "only the owner of this team writes to its agents"
        static let noAgent = "no agent of this team takes messages at that target"
        static let runtime = "the team's runtime refused the message"
        static let runtimePrefix = "the team's runtime refused the message: "
    }

    private static let whole: [String: MessageRefusal] = [
        Said.notFresh: .expired, Said.takesNone: .takesNone, Said.custody: .custody, Said.ownerOnly: .ownerOnly, Said.noAgent: .noAgent, Said.runtime: .runtime(nil),
    ]

    /// The refusal a message was held for; `said` is what the node repeated, if it said anything. A message the node holds as expired has none: it is `.expired`.
    public init(said: String?) {
        guard let said else {
            self = .node
            return
        }
        if let kind = Self.whole[said] {
            self = kind
        } else if said.hasPrefix(Said.runtimePrefix) {
            self = Self.runtimeReason(String(said.dropFirst(Said.runtimePrefix.count)))
        } else {
            self = .node
        }
    }

    /// The reasons a runtime gives, the three that are a kind of their own as that kind, and any other word as the node's.
    private static func runtimeReason(_ word: String) -> MessageRefusal {
        switch word {
        case "custody": .custody
        case "owner": .ownerOnly
        case "expired": .expired
        default: RuntimeReason(rawValue: word).map { .runtime($0) } ?? .node
        }
    }

    /// The one next step a refusal has, if it has one.
    public enum NextStep: Equatable, Sendable {
        /// How to fix a key this team does not take.
        case howToFix
        /// The words go back into the box as a new message.
        case writeAgain
        /// The agents there are to talk to.
        case seeAgents
    }

    public var nextStep: NextStep? {
        switch self {
        case .custody: .howToFix
        case .expired: .writeAgain
        case .noAgent: .seeAgents
        case .takesNone, .ownerOnly, .runtime, .node: nil
        }
    }
}

/// A message the node refused or let expire, in words: the one sentence of its cause (the lead is `Ja.Talk.Refusal.lead`), and the refusal for its one next step.
public struct RefusalLine: Equatable, Sendable {
    public let messageID: String
    public let refusal: MessageRefusal
    public let sentence: String
}
