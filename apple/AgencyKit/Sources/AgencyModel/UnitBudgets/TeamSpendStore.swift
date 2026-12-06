import AgencyAPI
import Foundation
import Observation

/// Where the teams' budget statuses read from: the home node's Client API. `NodeClient` is the real one.
public protocol TeamBudgetSource: Sendable {
    /// What the node says of itself, for the capability `budget`.
    func about() async throws -> About
    func budget(org: String, team: String) async throws -> BudgetStatus
}

extension NodeClient: TeamBudgetSource {}

/// The spend of each unit as the budget status of its teams gives it, read for the unit that is shown (the unit's own team and every team below it, as the web reads them).
///
/// One team refused (403, 404), or a node without the capability `budget`, means nothing is shown of the unit's spend and the unit is not asked again. Teams that failed are named and the
/// rest are shown; when every team failed, the read failed. A read that fails keeps what was read before. The amounts are business data: in memory only.
@MainActor
@Observable
public final class TeamSpendStore {
    public enum Read: Equatable, Sendable {
        case loading
        /// The unit has nothing to show (no team, the node does not offer it, or refused one).
        case none
        case ready([TeamReading])
        case failed(String)
    }

    public private(set) var reads: [String: Read] = [:]
    public private(set) var needsSignIn = false

    @ObservationIgnored private let source: any TeamBudgetSource
    @ObservationIgnored private var reading: Set<String> = []

    public init(source: any TeamBudgetSource) {
        self.source = source
    }

    public static func key(org: String, unit: String) -> String { "\(org)/\(unit)" }

    public func read(org: String, unit: String) -> Read { reads[Self.key(org: org, unit: unit)] ?? .loading }

    public func access(org: String, unit: String) -> TabAccess {
        switch read(org: org, unit: unit) {
        case .loading: needsSignIn ? .unknown : .loading
        case .none: .none
        case .ready: .available
        case .failed: .unknown
        }
    }

    /// Reads the budget status of each of `teams` (the unit ids that have a team). A read already running for the unit is not repeated.
    public func refresh(org: String, unit: String, teams: [String]) async {
        let key = Self.key(org: org, unit: unit)
        guard reads[key] != Read.none, reading.insert(key).inserted else { return }
        defer { reading.remove(key) }
        guard !teams.isEmpty else { reads[key] = Read.none; return }
        do {
            guard try await source.about().has(.budget) else { reads[key] = Read.none; return }
        } catch where DeskStore.isCancelled(error) {
            return
        } catch {
            return keep(key, failing: error)
        }
        let (source, org) = (source, org)
        let results = await withTaskGroup(of: (String, Result<BudgetStatus, any Error>).self) { group in
            for team in teams {
                group.addTask { (team, await Self.fetch(source, org: org, team: team)) }
            }
            var found: [String: Result<BudgetStatus, any Error>] = [:]
            for await (team, result) in group { found[team] = result }
            return found
        }
        apply(results, key: key, teams: teams)
    }

    private nonisolated static func fetch(_ source: any TeamBudgetSource, org: String, team: String) async -> Result<BudgetStatus, any Error> {
        do { return .success(try await source.budget(org: org, team: team)) } catch { return .failure(error) }
    }

    private func apply(_ results: [String: Result<BudgetStatus, any Error>], key: String, teams: [String]) {
        var readings: [TeamReading] = []
        var firstFailure: (any Error)?
        for team in teams {
            switch results[team] {
            case .success(let answer)?: readings.append(TeamReading(unit: team, answer: answer))
            case .failure(let error)?:
                if case NodeError.http(let status, _) = error, status == 403 || status == 404 { reads[key] = Read.none; return }
                if DeskStore.isCancelled(error) { return }
                firstFailure = firstFailure ?? error
                readings.append(TeamReading(unit: team, answer: nil))
            case nil: readings.append(TeamReading(unit: team, answer: nil))
            }
        }
        if let firstFailure, readings.allSatisfy({ $0.answer == nil }) { return keep(key, failing: firstFailure) }
        needsSignIn = false
        reads[key] = .ready(readings)
    }

    /// A failed read: the sign-in that ended is said as such, and what was read before stays.
    private func keep(_ key: String, failing error: any Error) {
        if let error = error as? NodeError, error == .sessionExpired || error == .notSignedIn { needsSignIn = true; return }
        if case .ready? = reads[key] { return }
        reads[key] = .failed(DeskStore.reason(error))
    }
}
