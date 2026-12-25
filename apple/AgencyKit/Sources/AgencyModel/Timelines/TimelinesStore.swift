import AgencyAPI
import Foundation
import Observation

/// Where a team's timelines are read from: the home node's Client API. `NodeClient` is the real one.
public protocol TimelinesSource: Sendable {
    /// What the node says of itself, for the capability `timelines`.
    func about() async throws -> About
    func timelines(org: String, team: String) async throws -> Timelines
}

extension NodeClient: TimelinesSource {}

/// What the timelines of a team are drawn as.
public enum TimelinesBody: Equatable, Sendable {
    /// The node has not answered yet.
    case loading
    /// The node does not list `timelines`: there is nothing of them to offer.
    case absent
    /// The read failed with nothing read before: its sentence and a way to read again.
    case failed(String)
    /// The last answer, and why reading again failed when it did.
    case answer(Timelines, refreshFailure: String?)
}

/// The timelines of the agents of a team. Asked again every poll while they are shown; a read that fails keeps what was read before. They are what the agents
/// are doing: in memory only, never written to the disk, a notification or a log.
@MainActor
@Observable
public final class TimelinesStore {
    public struct Team: Hashable, Sendable {
        public let org: String
        public let team: String

        public init(org: String, team: String) {
            self.org = org
            self.team = team
        }
    }

    /// What is known of one team.
    private struct Entry {
        var answer: Timelines?
        var failure: String?
        var isAbsent = false
    }

    private var entries: [Team: Entry] = [:]

    @ObservationIgnored private let source: any TimelinesSource
    @ObservationIgnored private var reading: Set<Team> = []

    public init(source: any TimelinesSource) {
        self.source = source
    }

    public func body(of team: Team) -> TimelinesBody {
        guard let entry = entries[team] else { return .loading }
        if entry.isAbsent { return .absent }
        if let answer = entry.answer { return .answer(answer, refreshFailure: entry.failure) }
        return entry.failure.map { .failed($0) } ?? .loading
    }

    /// Reads the team's timelines. A read already running for the team is not repeated. A failure stays shown until a read answers.
    public func refresh(_ team: Team) async {
        guard reading.insert(team).inserted else { return }
        await read(team)
    }

    /// Reads again on the person's word: a failure with nothing read is shown as not read yet until the node answers.
    public func reload(_ team: Team) async {
        guard reading.insert(team).inserted else { return }
        if entries[team]?.answer == nil { entries[team] = nil }
        await read(team)
    }

    private func read(_ team: Team) async {
        defer { reading.remove(team) }
        do {
            guard try await source.about().has(.timelines) else {
                entries[team] = Entry(isAbsent: true)
                return
            }
            let answer = try await source.timelines(org: team.org, team: team.team)
            // An answer about another team is not this team's.
            guard answer.org == team.org, answer.team == team.team else { throw TimelinesError.otherTeam }
            entries[team] = Entry(answer: answer)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            var entry = entries[team] ?? Entry()
            entry.failure = DeskStore.reason(error)
            entry.isAbsent = false
            entries[team] = entry
        }
    }
}

enum TimelinesError: Error, LocalizedError {
    case otherTeam
    var errorDescription: String? { Ja.AgentTimelines.failed }
}
