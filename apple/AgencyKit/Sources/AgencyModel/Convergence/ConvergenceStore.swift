import AgencyAPI
import Foundation
import Observation

/// Where the versions each node holds are read from: the home node's Client API. `NodeClient` is the real one.
public protocol ConvergenceSource: Sendable {
    /// What the node says of itself, for the capability `convergence`.
    func about() async throws -> About
    func orgConvergence(org: String) async throws -> OrgConvergence
}

extension NodeClient: ConvergenceSource {}

/// What the region under an org's tree is drawn as.
public enum ConvergenceBody: Equatable, Sendable {
    /// The node shows this org no versions (it does not list `convergence`, or the viewer is not the owner, or it does not know the org), or has not said yet: nothing is drawn, no title and no gap.
    case hidden
    /// The first read is awaited: the title stays and the lines are placeholders, never a version.
    case loading
    /// The read failed with nothing read before: its sentence and a way to read again.
    case failed(String)
    case answer(OrgConvergence)
}

/// Which version of an org's definition each node holds, for the owner, as the org screen draws it. Asked again every poll while the screen is shown; a read that fails keeps what was read
/// before. The answer is business data: in memory only, never written to the disk, a notification or a log.
@MainActor
@Observable
public final class ConvergenceStore {
    /// What is known of one org.
    public struct Entry: Equatable, Sendable {
        public var answer: OrgConvergence?
        /// Why the last read failed; `nil` when it worked.
        public var failure: String?
        /// The node shows this org nothing.
        public var isRefused = false
    }

    public private(set) var entries: [String: Entry] = [:]

    @ObservationIgnored private let source: any ConvergenceSource
    @ObservationIgnored private var reading: Set<String> = []

    public init(source: any ConvergenceSource) {
        self.source = source
    }

    public func body(of org: String) -> ConvergenceBody {
        guard let entry = entries[org], !entry.isRefused else { return .hidden }
        if let answer = entry.answer { return .answer(answer) }
        return entry.failure.map { .failed($0) } ?? .loading
    }

    /// Reads the org's versions, unless the node has said it shows none, or a read failed before any worked (a poll would put the sentence back to waiting; `reload` asks again). A read
    /// already running for the org is not repeated.
    public func refresh(org: String) async {
        let known = entries[org]
        guard known?.isRefused != true, known?.failure == nil || known?.answer != nil, reading.insert(org).inserted else { return }
        await read(org: org)
    }

    /// Reads again after a failure, on the owner's word.
    public func reload(org: String) async {
        guard entries[org]?.isRefused != true, reading.insert(org).inserted else { return }
        if entries[org]?.answer == nil { entries[org] = nil }
        await read(org: org)
    }

    private func read(org: String) async {
        defer { reading.remove(org) }
        do {
            guard try await source.about().has(.convergence) else {
                entries[org] = Entry(isRefused: true)
                return
            }
            if entries[org] == nil { entries[org] = Entry() }
            let answer = try await source.orgConvergence(org: org)
            // An answer about another org is not this org's.
            guard answer.org == org else { throw ConvergenceError.otherOrg }
            entries[org] = Entry(answer: answer)
        } catch NodeError.http(let status, _) where status == 403 || status == 404 {
            entries[org] = Entry(isRefused: true)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            var entry = entries[org] ?? Entry()
            entry.failure = DeskStore.reason(error)
            entries[org] = entry
        }
    }
}

enum ConvergenceError: Error, LocalizedError {
    case otherOrg
    var errorDescription: String? { Ja.Convergence.reason(.badAnswer) }
}
