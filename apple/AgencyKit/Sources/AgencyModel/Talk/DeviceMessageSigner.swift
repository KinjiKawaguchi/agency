import AgencyAPI
import AgencyProtocol
import Foundation

/// What the sender of a message needs from the node. `NodeClient` is the real one.
public protocol MessagePoster: SigningPoster, MessageSubmitter {}

extension NodeClient: MessagePoster {}

/// What the owner wrote and to whom, before it is signed.
public struct DraftMessage: Equatable, Sendable {
    public let org: String
    public let team: String
    /// The agent's `talkWith`, as the node gave it.
    public let talkWith: String
    public let agentLabel: String
    /// The words as written: they are trimmed when the message is made.
    public let text: String
    /// The reply this message answers: a hint for the agent and the screen.
    public let inReplyTo: String?

    public init(org: String, team: String, talkWith: String, agentLabel: String, text: String, inReplyTo: String? = nil) {
        self.org = org
        self.team = team
        self.talkWith = talkWith
        self.agentLabel = agentLabel
        self.text = text
        self.inReplyTo = inReplyTo
    }
}

/// Signs a message with this device's key: the body is made from the draft (the words trimmed, the id from 16 bytes of randomness, the node's time), checked
/// against the shape the node requires, and signed after the owner confirms (Face ID, in the app) with the device's id as its signer. It sends nothing: the signed
/// message is kept in the outbox and sent from there. What it needs from the node is read once and kept, as for a decision.
public struct DeviceMessageSigner: Sendable {
    private let poster: any MessagePoster
    private let signer: any DeviceSigner
    private let randomBytes: @Sendable () -> [UInt8]
    private let context: SigningContext

    /// Where the key that signs the messages is kept, as the key's signer says it; `nil` when the claim is of another key than the one that signs.
    public var custody: DeviceKeyCustody? { signer.ownCustody }

    public init(
        poster: any MessagePoster, signer: any DeviceSigner,
        randomBytes: @escaping @Sendable () -> [UInt8] = { (0..<16).map { _ in UInt8.random(in: .min ... .max) } },
        clock: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.poster = poster
        self.signer = signer
        self.randomBytes = randomBytes
        context = SigningContext(poster: poster, signer: signer, clock: clock)
    }

    public func sign(_ draft: DraftMessage) async throws -> SignedMessage {
        let text = MessageBody.trimmed(draft.text)
        // The words are refused before anything is asked of the node or of the owner's face.
        if let problem = MessageBody.problem(in: text) { throw problem }
        let (account, deviceID) = try await context.accountAndDevice(in: draft.org)
        guard let id = DecisionEnvelope.makeID(randomBytes: randomBytes()) else { throw MessageError.malformedID(field: "id") }
        let now = await poster.nodeNow()
        let message = MessageBody(
            id: id, org: draft.org, team: draft.team, to: draft.talkWith, text: text, inReplyTo: draft.inReplyTo,
            account: account, at: Timestamp.string(from: now)
        )
        try message.validate()
        let signedBytes = try signedText(kind: .message, body: message.json)
        let signature = try await signer.sign(signedBytes, reason: Ja.Talk.faceIDReason(agent: draft.agentLabel))
        return SignedMessage(message: message, signer: deviceID, signature: signature.base64EncodedString())
    }
}
