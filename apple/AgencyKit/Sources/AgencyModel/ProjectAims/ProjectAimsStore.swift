import AgencyAPI
import Foundation
import Observation

/// Where the org's definition is read from: the home node's Client API. `NodeClient` is the real one.
public protocol ProjectAimsSource: Sendable {
    func orgDefinition(org: String) async throws -> OrgDefinition
}

extension NodeClient: ProjectAimsSource {}

/// What the aim of a project is drawn from.
public enum ProjectAimsBody: Equatable, Sendable {
    /// The read is awaited: a bar, never "no aim".
    case loading
    /// The read failed with nothing read before: its sentence and a way to read again, never "no aim".
    case failed(String)
    case answer(OrgDefinition)
}

/// The org's definition, which holds the aims of the teams' plans, as the detail of a project reads it (`orgDefinitionQuery` of the web). Read when a detail asks; a read that fails keeps what
/// was read before. The answer is business data: in memory only, never written to the disk, a notification or a log.
@MainActor
@Observable
public final class ProjectAimsStore {
    /// What is known of one org.
    public struct Entry: Equatable, Sendable {
        public var definition: OrgDefinition?
        /// Why the last read failed; `nil` when it worked.
        public var failure: String?
    }

    public private(set) var entries: [String: Entry] = [:]

    @ObservationIgnored private let source: any ProjectAimsSource
    @ObservationIgnored private var reading: Set<String> = []

    public init(source: any ProjectAimsSource) {
        self.source = source
    }

    public func body(of org: String) -> ProjectAimsBody {
        guard let entry = entries[org] else { return .loading }
        if let definition = entry.definition { return .answer(definition) }
        return entry.failure.map { .failed($0) } ?? .loading
    }

    /// Reads the org's definition, unless a read of it is running. A read that failed before any worked is asked again only by `reload`.
    public func refresh(org: String) async {
        let known = entries[org]
        guard known?.failure == nil || known?.definition != nil else { return }
        await read(org: org)
    }

    /// Reads again after a failure, on the viewer's word: the aim is a bar until it answers or fails again.
    public func reload(org: String) async {
        if entries[org]?.definition == nil { entries[org] = nil }
        await read(org: org)
    }

    private func read(org: String) async {
        guard reading.insert(org).inserted else { return }
        defer { reading.remove(org) }
        do {
            let definition = try await source.orgDefinition(org: org)
            // An answer about another org is not this org's definition.
            guard definition.org == org else { throw ProjectAimsError.otherOrg }
            entries[org] = Entry(definition: definition)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            var entry = entries[org] ?? Entry()
            entry.failure = DeskStore.reason(error)
            entries[org] = entry
        }
    }
}

enum ProjectAimsError: Error, LocalizedError {
    case otherOrg
    var errorDescription: String? { Ja.Failure.unreadable }
}
