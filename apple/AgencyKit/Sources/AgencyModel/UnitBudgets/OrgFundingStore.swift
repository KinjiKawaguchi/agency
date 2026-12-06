import AgencyAPI
import Foundation
import Observation

/// Where the funding of the nodes reads from: the home node's Client API. `NodeClient` is the real one.
public protocol OrgFundingSource: Sendable {
    /// What the node says of itself, for the capability `orgProgress`.
    func about() async throws -> About
    func orgFunding(org: String) async throws -> OrgFunding
}

extension NodeClient: OrgFundingSource {}

/// The funding of every node of an org, with the thresholds of the home node's sources, for the 予算 tab's subscriptions. The route is the owner's: anyone else is refused (403, 404) and
/// then nothing of it is shown and it is not asked again. A read that fails keeps what was read before. The numbers are the owner's business data: in memory only.
@MainActor
@Observable
public final class OrgFundingStore {
    public enum Read: Equatable, Sendable {
        case loading
        /// The node does not offer it, or the viewer is not the owner.
        case none
        case ready(OrgFunding)
        case failed(String)
    }

    public private(set) var reads: [String: Read] = [:]
    public private(set) var needsSignIn = false

    @ObservationIgnored private let source: any OrgFundingSource
    @ObservationIgnored private var reading: Set<String> = []

    public init(source: any OrgFundingSource) {
        self.source = source
    }

    public func read(org: String) -> Read { reads[org] ?? .loading }

    public func access(of org: String) -> TabAccess {
        switch read(org: org) {
        case .loading: needsSignIn ? .unknown : .loading
        case .none: .none
        case .ready: .available
        case .failed: .unknown
        }
    }

    public func refresh(org: String) async {
        guard reads[org] != Read.none, reading.insert(org).inserted else { return }
        defer { reading.remove(org) }
        do {
            guard try await source.about().has(.orgProgress) else { reads[org] = Read.none; return }
            let answer = try await source.orgFunding(org: org)
            needsSignIn = false
            reads[org] = .ready(answer)
        } catch NodeError.http(let status, _) where status == 403 || status == 404 {
            reads[org] = Read.none
        } catch where DeskStore.isCancelled(error) {
            return
        } catch {
            keep(org, failing: error)
        }
    }

    /// A failed read: the sign-in that ended is said as such, and what was read before stays.
    private func keep(_ org: String, failing error: any Error) {
        if let error = error as? NodeError, error == .sessionExpired || error == .notSignedIn { needsSignIn = true; return }
        if case .ready? = reads[org] { return }
        reads[org] = .failed(DeskStore.reason(error))
    }
}
