import AgencyAPI
import AgencyProtocol
import Foundation

/// A message to an agent that is signed and kept on the device until the node has taken it (#808, part 4). Everything the send needs is in it: the signed
/// message as it will be sent, again and again if need be (the same id, so the node keeps it once), and what the conversation and the tray say of it. It survives
/// the app being closed or killed. It answers no request, so it keeps nothing off the desk: its `itemID` is its own.
public struct PendingMessage: Codable, Equatable, Identifiable, Sendable, KeptItem {
    /// The message as it is sent: the very body that was signed, with its signer and signature. It is the only copy of the words, the target and the id, so what
    /// the conversation shows, what a discard gives back and what a resend sends are the signed ones and cannot differ.
    public let signed: SignedMessage
    /// The agent's label as the owner saw it when they wrote.
    public let agentLabel: String
    public let createdAt: Date
    public private(set) var attempts: Int
    public private(set) var nextAttemptAt: Date?
    public private(set) var failure: Failure?

    /// Why the last send did not take.
    public struct Failure: Codable, Equatable, Sendable {
        /// What the node said, or what went wrong on the way, as it came: never made up.
        public let reason: String
        /// A refusal that will not change by sending again: only the owner can act on it (discard it and write it again).
        public let isFinal: Bool
        /// The home node did not take the message in the hour it is tried for: it was not reached, and nothing it said is the reason.
        public let isUnreachable: Bool

        public init(reason: String, isFinal: Bool, isUnreachable: Bool = false) {
            self.reason = reason
            self.isFinal = isFinal
            self.isUnreachable = isUnreachable
        }

        /// A message kept before the field existed has none, and was not stopped for the hour.
        public init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: CodingKeys.self)
            reason = try container.decode(String.self, forKey: .reason)
            isFinal = try container.decode(Bool.self, forKey: .isFinal)
            isUnreachable = try container.decodeIfPresent(Bool.self, forKey: .isUnreachable) ?? false
        }
    }

    /// How long a message is tried for: the hour after which an agent that is away lets it expire, so that a home node that has not taken it by then has not been reached.
    /// The web's `MESSAGE_TRIED_FOR_MS`.
    public static let triedFor: TimeInterval = 60 * 60

    /// Whether the hour it is tried for has passed since it was written.
    public func isTriedOut(at now: Date) -> Bool { now.timeIntervalSince(createdAt) >= Self.triedFor }

    /// It stops being tried: the node was not reached in the hour, and the owner sends it again or discards it.
    public mutating func stopUnreachable() {
        failure = Failure(reason: failure?.reason ?? "", isFinal: true, isUnreachable: true)
        nextAttemptAt = nil
    }

    public init(signed: SignedMessage, agentLabel: String, createdAt: Date) {
        self.signed = signed
        self.agentLabel = agentLabel
        self.createdAt = createdAt
        attempts = 0
        nextAttemptAt = nil
        failure = nil
    }

    /// The message's id: what makes a resend the same message.
    public var id: String { signed.message.id }
    public var org: String { signed.message.org }
    public var team: String { signed.message.team }
    /// The agent's `talkWith`: the conversation it belongs to.
    public var talkWith: String { signed.message.to }
    /// The words that were signed.
    public var text: String { signed.message.text }

    /// What it keeps off the desk: nothing of the desk's. A key no request has.
    public var itemID: String { "message:\(org)/\(team)/\(id)" }

    /// Whether it is the message of this conversation.
    public func isIn(org: String, team: String, talkWith: String) -> Bool {
        self.org == org && self.team == team && self.talkWith == talkWith
    }

    public var isFinallyRefused: Bool { failure?.isFinal == true }

    public func isDue(at now: Date) -> Bool {
        !isFinallyRefused && (nextAttemptAt ?? .distantPast) <= now
    }

    public mutating func recordFailure(reason: String, isFinal: Bool, retryAt: Date?) {
        attempts += 1
        failure = Failure(reason: reason, isFinal: isFinal)
        nextAttemptAt = isFinal ? nil : retryAt
    }

    public mutating func readyToSendAgain() {
        failure = nil
        nextAttemptAt = nil
    }
}
