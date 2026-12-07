import AgencyAPI
import Foundation
import Observation

/// Where the projects' progress is read from: the home node's Client API. `NodeClient` is the real one.
public protocol ProjectsProgressSource: Sendable {
    /// What the node says of itself, for the capability `projectProgress`.
    func about() async throws -> About
    func projectsProgress(org: String) async throws -> ProjectsProgress
}

extension NodeClient: ProjectsProgressSource {}

/// What the projects of a unit's tasks are drawn as.
public enum ProjectsProgressBody: Equatable, Sendable {
    /// The node has no progress to show for this org (it does not list `projectProgress`, or the viewer is not the owner, or it does not know the org), or has not said yet: the projects are
    /// drawn as the list is, with no empty strip where the bars would be.
    case plain
    /// The first read is awaited: the names stay and only the bars are placeholders.
    case loading
    /// The read failed with nothing read before: its sentence and a way to read again.
    case failed(String)
    case answer(ProjectsProgress)
}

/// How far each project of an org moved in the last 24 hours, for the owner, as the tasks tab of a unit draws it. Asked again every poll while the tab is shown; a read that fails keeps
/// what was read before. The answer is business data: in memory only, never written to the disk, a notification or a log.
@MainActor
@Observable
public final class ProjectsProgressStore {
    /// What is known of one org.
    public struct Entry: Equatable, Sendable {
        public var answer: ProjectsProgress?
        /// Why the last read failed; `nil` when it worked.
        public var failure: String?
        /// The node has nothing to tell of this org's progress.
        public var isRefused = false
    }

    public private(set) var entries: [String: Entry] = [:]

    @ObservationIgnored private let source: any ProjectsProgressSource
    @ObservationIgnored private var reading: Set<String> = []

    public init(source: any ProjectsProgressSource) {
        self.source = source
    }

    public func body(of org: String) -> ProjectsProgressBody {
        guard let entry = entries[org], !entry.isRefused else { return .plain }
        if let answer = entry.answer { return .answer(answer) }
        return entry.failure.map { .failed($0) } ?? .loading
    }

    /// Reads the org's progress, unless the node has said it has none, or a read failed before any worked (a poll would put the sentence back to waiting; `reload` asks again). A read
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
            guard try await source.about().has(.projectProgress) else {
                entries[org] = Entry(isRefused: true)
                return
            }
            if entries[org] == nil { entries[org] = Entry() }
            let answer = try await source.projectsProgress(org: org)
            // An answer about another org is not this org's progress.
            guard answer.org == org else { throw ProjectsProgressError.otherOrg }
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

enum ProjectsProgressError: Error, LocalizedError {
    case otherOrg
    var errorDescription: String? { Ja.ProjectProgress.failed }
}
