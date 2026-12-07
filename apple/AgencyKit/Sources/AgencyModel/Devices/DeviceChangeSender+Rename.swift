import AgencyAPI
import AgencyProtocol
import Foundation

/// Renames a device of the person's in the orgs a plan names.
public protocol DeviceRenamer: Sendable {
    func rename(_ plan: DeviceRenamePlan) async throws -> [DeviceRenameAnswer]
}

extension DeviceChangeSender: DeviceRenamer {
    /// Gives a device of the person's its new name in each org the plan names: a change for each, stamped with the node's time, all signed on one confirmation by this
    /// device as its own id in that org, and sent one by one. What is signed is the id of the device as the node gave it, never a shown one. **One org's failure does not
    /// keep the others from being asked**: each org is its own change, and what each answered is returned, so that the person is told where it did not go through.
    /// - Returns: what the node answered for each org, in the order they were sent; none when the plan sends nothing.
    /// - Throws: before anything is sent, when the name cannot be sent or the change cannot be signed (the person declined, for one).
    public func rename(_ plan: DeviceRenamePlan) async throws -> [DeviceRenameAnswer] {
        guard plan.problem == nil else { throw DeviceChangeSenderError.unusableName }
        guard !plan.targets.isEmpty else { return [] }
        _ = try await poster.refreshSession()
        let me = try await poster.me()
        var changes: [DeviceChange] = []
        for target in plan.targets {
            let now = Timestamp.string(from: await poster.nodeNow())
            let change = DeviceChange(org: target.org, account: me.account.id, operation: .rename(device: target.deviceID, label: plan.label), at: now)
            try change.validate()
            changes.append(change)
        }
        let texts = try changes.map { try signedText(kind: .device, body: $0.json) }
        let signatures = try await signer.signEach(texts, reason: Ja.Devices.Rename.faceIDReason(plan.label, orgs: plan.targets.count))
        var answers: [DeviceRenameAnswer] = []
        for (index, target) in plan.targets.enumerated() {
            let signed = SignedDeviceChange(change: changes[index], signer: target.signer, signature: signatures[index].base64EncodedString())
            do {
                answers.append(.answered(org: target.org, try await poster.submitDeviceChange(signed)))
            } catch is CancellationError {
                throw CancellationError()
            } catch {
                answers.append(.failed(org: target.org, error))
            }
        }
        return answers
    }
}
