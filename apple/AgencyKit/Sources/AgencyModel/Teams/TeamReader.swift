import AgencyAPI
import Foundation

/// What a screen that lists teams reads: the account and each team's view.
public protocol TeamSnapshotSource: Sendable {
    func me() async throws -> Me
    func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot
}

extension NodeClient: TeamSnapshotSource {}

/// Where a team's token use is read from.
public protocol TeamUsageSource: Sendable {
    func usage(org: String, team: String, days: Int) async throws -> TokenUsage
}

extension NodeClient: TeamUsageSource {}

/// What the overview and the costs screen read from: the home node's Client API. `NodeClient` is the real one.
public protocol OverviewSource: TeamSnapshotSource, TeamUsageSource {}

extension NodeClient: OverviewSource {}

/// Why a team could not be read.
public struct TeamFailure: Equatable, Sendable {
    public let reason: String
    /// The Access session is over: the sign-in has to run again before anything can be read.
    public let signInEnded: Bool

    init(reason: String, signInEnded: Bool) {
        self.reason = reason
        self.signInEnded = signInEnded
    }

    @MainActor
    public init(error: Error) {
        reason = DeskStore.reason(error)
        signInEnded = (error as? NodeError).map { $0 == .sessionExpired || $0 == .notSignedIn } ?? false
    }
}

/// Reads every team of the given orgs at once, handing each outcome over as it arrives, so one slow
/// team does not hold back the others.
enum TeamReader {
    /// `org/team`, the key a team is known by across orgs.
    static func key(org: String, team: String) -> String { "\(org)/\(team)" }

    /// What a team is called on the screens: the account's own list of teams names it (`TeamRef.label`, which is the unit's label in an org written in units); where that list
    /// has no name, the name its runtime reports; its id last. A runtime may report the id for a unit that has a label, and the id is not what the owner calls it.
    static func name(of team: TeamRef, reported: String) -> String {
        [team.label, reported].first { !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty } ?? team.id
    }

    /// A team whose view is not ready is asked again (`retry`) while the others are shown; only a read that
    /// keeps failing is handed over as a failure.
    @MainActor
    static func read(
        _ orgs: [OrgRef], readBy account: String, from source: some TeamSnapshotSource, retry: RetryPolicy,
        each: @MainActor (String, Result<TeamSnapshot, Error>) -> Void
    ) async {
        await withTaskGroup(of: (String, Result<TeamSnapshot, Error>).self) { group in
            for org in orgs {
                for team in org.teams {
                    let key = key(org: org.id, team: team.id)
                    group.addTask {
                        do {
                            let snapshot = try await retry.run { try await source.teamSnapshot(org: org.id, team: team.id) }
                            return (key, .success(snapshot.labeled(name(of: team, reported: snapshot.view.label)).read(by: account)))
                        } catch { return (key, .failure(error)) }
                    }
                }
            }
            for await (key, result) in group {
                // A read that was cancelled (the screen went away) says nothing about the team.
                if case .failure(let error) = result, error is CancellationError || (error as? URLError)?.code == .cancelled { continue }
                each(key, result)
            }
        }
    }
}
