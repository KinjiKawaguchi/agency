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

/// What a team's read came to: nothing yet, the node's answer, or a failure.
public typealias TimelinesReading = Reading<Timelines, String>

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

    private var readings: [Team: TimelinesReading] = [:]
    /// The teams of a node that said it does not list `timelines`.
    private var absent: Set<Team> = []

    @ObservationIgnored private let source: any TimelinesSource
    @ObservationIgnored private var asking: Set<Team> = []

    public init(source: any TimelinesSource) {
        self.source = source
    }

    /// The team's read, or `nil` when the node does not list `timelines`: there is nothing of them to offer.
    public func reading(of team: Team) -> TimelinesReading? {
        absent.contains(team) ? nil : (readings[team] ?? .loading)
    }

    /// Reads the team's timelines. A read already running for the team is not repeated. A failure stays shown until a read answers.
    public func refresh(_ team: Team) async {
        guard asking.insert(team).inserted else { return }
        await read(team)
    }

    /// Reads again on the person's word: a failure with nothing read is shown as not read yet until the node answers.
    public func reload(_ team: Team) async {
        guard asking.insert(team).inserted else { return }
        if readings[team]?.whole == nil { readings[team] = nil }
        await read(team)
    }

    private func read(_ team: Team) async {
        defer { asking.remove(team) }
        do {
            guard try await source.about().has(.timelines) else {
                absent.insert(team)
                readings[team] = nil
                return
            }
            absent.remove(team)
            let answer = try await source.timelines(org: team.org, team: team.team)
            // An answer about another team is not this team's.
            guard answer.org == team.org, answer.team == team.team else { throw TimelinesError.otherTeam }
            readings[team] = .complete(answer)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch NodeError.http(let status, let message) where status == 403 || status == 404 {
            // The node no longer shows this team's to this person (404 once they or the team left the org): what was read before is not to stay.
            readings[team] = .unreadable(failures: [ReadFailure(why: DeskStore.reason(NodeError.http(status: status, message: message)))])
        } catch {
            let why = DeskStore.reason(error)
            if let held = readings[team]?.whole {
                readings[team] = .complete(held, refreshFailed: why)
            } else {
                readings[team] = .unreadable(failures: [ReadFailure(why: why)])
            }
        }
    }
}

enum TimelinesError: Error, LocalizedError {
    case otherTeam
    var errorDescription: String? { Ja.AgentTimelines.failed }
}
