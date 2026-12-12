import AgencyAPI
import Foundation
import Observation

/// Where the orgs' recovery keys are read from: the node's answer about the viewer (`GET /api/me`), the same read as everything that shows the viewer.
public protocol OrgRecoveryKeysSource: Sendable {
    func me() async throws -> Me
}

extension NodeClient: OrgRecoveryKeysSource {}

/// Whether each org this node holds the root key of has a recovery key, for the settings' row 復旧の鍵.
///
/// The row is the owner's: it is offered once the node has said which orgs' root keys it holds and there is one, and not before, so that a viewer who is not the owner never sees it
/// come and go. A read that fails leaves what was shown, and shows nothing when there was nothing: no row, as for the other rows of the owner. Nothing is kept: a read is the
/// node's word at that moment.
@MainActor
@Observable
public final class OrgRecoveryKeysStore {
    /// What the node said at the last read that was answered; `nil` before one was.
    public private(set) var keys: [OrgRecoveryKey]?
    @ObservationIgnored private let source: any OrgRecoveryKeysSource

    public init(source: any OrgRecoveryKeysSource) {
        self.source = source
    }

    /// Whether the row is drawn: the node has said, and holds the root key of an org.
    public var isOffered: Bool { !(keys ?? []).isEmpty }

    /// Asks the node who the viewer is. An answer that does not come leaves what is shown as it is.
    public func refresh() async {
        guard let me = try? await source.me() else { return }
        keys = OrgRecoveryKey.of(me.orgs)
    }
}
