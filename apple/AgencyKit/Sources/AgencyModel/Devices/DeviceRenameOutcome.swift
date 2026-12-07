import AgencyAPI
import Foundation

/// What the node answered for the rename in one org.
public enum DeviceRenameAnswer: Sendable {
    case answered(org: String, DeviceChangeResult)
    /// The node refused it, or could not be asked.
    case failed(org: String, any Error)
}

/// What one rename did, org by org, and what is said of it (the web's `RenameOutcome`): which orgs took it, which hold it for the root key's node, which failed and why,
/// and where this device cannot sign.
public struct DeviceRenameOutcome: Sendable {
    public let label: String
    /// The orgs that now give the new name.
    public let renamed: [String]
    /// The orgs where the root's node holds the rename for its owner to sign.
    public let held: [String]
    /// The orgs where the node refused it or could not be asked, with what it said.
    public let failed: [(org: String, reason: String)]
    /// The orgs where this device is not added, so that it cannot sign.
    public let notSigned: [String]
    /// What the node said of a rename it took while it was asleep, or in a form this app does not know.
    private let nodeWords: [String]

    /// - Parameter reason: what a failure says, in the app's words (it needs the main actor's failure words, so the store gives it).
    @MainActor
    public init(plan: DeviceRenamePlan, answers: [DeviceRenameAnswer], reason: (any Error) -> String) {
        label = plan.label
        notSigned = plan.stillIn
        var renamed: [String] = []
        var held: [String] = []
        var failed: [(org: String, reason: String)] = []
        var words: [String] = []
        for answer in answers {
            switch answer {
            case .failed(let org, let error):
                failed.append((org, reason(error)))
            case .answered(let org, let result):
                switch result.outcome {
                case .pending: held.append(org)
                case .unknown: failed.append((org, Ja.Devices.unknownOutcome(result.message)))
                case .queued:
                    renamed.append(org)
                    words.append(Ja.Devices.queued(result.message))
                case .applied, .delivered: renamed.append(org)
                }
            }
        }
        self.renamed = renamed
        self.held = held
        self.failed = failed
        nodeWords = words.reduce(into: []) { if !$0.contains($1) { $0.append($1) } }
    }

    /// The orgs that still give the old name: where the rename is held, where it failed, and where this device cannot sign.
    public var stillOld: [String] { held + failed.map(\.org) + notSigned }

    /// What is said at once: that the name changed, in every org or in some. Nothing when no org took it.
    public var notice: String? {
        if stillOld.isEmpty { return Ja.Devices.Rename.renamed(label) }
        return renamed.isEmpty ? nil : Ja.Devices.Rename.renamedIn(label, orgs: renamed.joined(separator: "、"))
    }

    /// What stays on the device's row, one line each: where it cannot sign, where it waits for the root key's node (with the command), where it failed, and which orgs
    /// still give the old name.
    public var notes: [String] {
        var lines: [String] = []
        if !notSigned.isEmpty { lines.append(Ja.Devices.Rename.notAddedIn(notSigned.joined(separator: "、"))) }
        if !held.isEmpty { lines.append(Ja.Devices.Rename.pendingRoot(command: RootChangeNotice.command)) }
        lines += failed.map { Ja.Devices.Rename.failedIn($0.org, reason: $0.reason) }
        if !stillOld.isEmpty { lines.append(Ja.Devices.Rename.stillOld(stillOld.joined(separator: "、"))) }
        return lines + nodeWords
    }
}
