import AgencyAPI
import AgencyProtocol
import Foundation

/// What approving a held change needs from the node. `NodeClient` is the real one.
public protocol HeldApprovalPoster: Sendable {
    func heldApprovalTerms(org: String, id: String) async throws -> HeldApprovalTerms
    func approveHeld(_ approval: SignedHeldApproval) async throws -> HeldApproved
    func devices() async throws -> DeviceList
    func refreshSession() async throws -> Session
    func nodeNow() async -> Date
}

extension NodeClient: HeldApprovalPoster {}

public enum HeldApprovalSenderError: Error, Equatable, LocalizedError, Sendable {
    /// The node answered with another change than the one asked for: nothing is shown or signed.
    case anotherChange
    /// The change needs a better kept key than this device's, as the org lists it.
    case needsHardware

    public var errorDescription: String? {
        switch self {
        case .anotherChange: Ja.Failure.unreadable
        case .needsHardware: Ja.HeldApproval.needsHardware
        }
    }
}

/// Reads the terms of a held change and approves it with this device's key.
public protocol HeldApprover: Sendable {
    /// Where this device keeps its key; `nil` when the custody it states is not of its own key.
    var ownCustody: Custody? { get }
    func terms(org: String, id: String) async throws -> HeldApprovalTerms
    func approve(_ terms: HeldApprovalTerms) async throws -> HeldApproved
}

/// Signs, after the person confirms (Face ID, in the app), an approval of exactly the change in the terms the screen showed, and sends it to the root's node. The device's custody, as
/// the org lists it now, is checked against the terms before the terms are shown and again before the signature.
public struct HeldApprovalSender: HeldApprover {
    private let poster: any HeldApprovalPoster
    private let signer: any DeviceSigner
    private let randomBytes: @Sendable () -> [UInt8]

    public init(
        poster: any HeldApprovalPoster, signer: any DeviceSigner,
        randomBytes: @escaping @Sendable () -> [UInt8] = { (0..<16).map { _ in UInt8.random(in: .min ... .max) } }
    ) {
        self.poster = poster
        self.signer = signer
        self.randomBytes = randomBytes
    }

    public var ownCustody: Custody? { signer.ownCustody?.word }

    public func terms(org: String, id: String) async throws -> HeldApprovalTerms {
        let terms = try await poster.heldApprovalTerms(org: org, id: id)
        guard terms.org == org, terms.change.id == id else { throw HeldApprovalSenderError.anotherChange }
        _ = try await ownDevice(for: terms)
        return terms
    }

    public func approve(_ terms: HeldApprovalTerms) async throws -> HeldApproved {
        // The node's clock is read first: the approval is good for ten minutes of it.
        _ = try await poster.refreshSession()
        let device = try await ownDevice(for: terms)
        let now = await poster.nodeNow()
        let approval = HeldApproval(
            org: terms.org, root: terms.root, account: terms.account, device: device, handle: terms.change.id, change: try HeldApproval.changeDigest(of: terms.change.json),
            after: terms.after, afterDigest: terms.afterDigest, once: HeldApproval.makeOnce(randomBytes: randomBytes()),
            at: Timestamp.string(from: now), ends: Timestamp.string(from: now.addingTimeInterval(HeldApproval.life))
        )
        try approval.validate()
        let signature = try await signer.sign(try signedText(kind: .heldApproval, body: approval.json), reason: Ja.HeldApproval.faceIDReason(terms.change.kind))
        return try await poster.approveHeld(SignedHeldApproval(approval: approval, signature: signature.base64EncodedString()))
    }

    /// This device's id in the change's org, as the node lists it now, when its custody is enough for what the terms need.
    private func ownDevice(for terms: HeldApprovalTerms) async throws -> String {
        let key = signer.publicKey.string
        let listed = try await poster.devices().orgs.first { $0.org == terms.org }?.devices.first { $0.publicKey == key }
        guard let listed else { throw DeviceDecisionError.notAdded(org: terms.org) }
        guard HeldApprovalRules.canApprove(with: listed.custody, needing: terms.custody) else { throw HeldApprovalSenderError.needsHardware }
        return listed.id
    }
}
