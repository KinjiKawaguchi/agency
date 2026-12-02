import AgencyAPI
import Foundation
import Observation

/// The participants and work screen: every team the account can read, each with its participants, work and epics.
@MainActor
@Observable
public final class PeopleStore {
    public enum Loading: Equatable, Sendable {
        case idle
        case loading
        case loaded
        case failed(String)
    }

    public private(set) var loading: Loading = .idle
    /// Whether a read has finished at least once. Set once and never reset: a refresh under way, a failed one or a cancelled one
    /// does not make the screen unread again, so an account with nothing in it keeps saying so instead of going back to bars.
    public private(set) var hasAnswered = false
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false
    /// The teams that were read, in the order the node lists them.
    public private(set) var sections: [PeopleSection] = []
    /// Teams that could not be read, by `org/team`, with the reason.
    public private(set) var failures: [String: String] = [:]

    @ObservationIgnored private let source: any TeamSnapshotSource
    @ObservationIgnored private let retry: RetryPolicy
    @ObservationIgnored private let flight = SingleFlight()
    /// The last answer of each team that was read, so a later failed read does not take the team off the screen.
    @ObservationIgnored private var lastRead: [String: Team] = [:]

    public init(source: any TeamSnapshotSource, retry: RetryPolicy = .standard) {
        self.source = source
        self.retry = retry
    }

    /// Reads again. A read already running is waited for, not repeated.
    public func refresh() async {
        await flight.run { await self.reload() }
    }

    private func reload() async {
        let before = loading
        loading = .loading
        do {
            let me = try await source.me()
            let order = me.orgs.flatMap { org in org.teams.map { TeamReader.key(org: org.id, team: $0.id) } }
            var read = lastRead.filter { order.contains($0.key) }
            var failed: [String: TeamFailure] = [:]
            await TeamReader.read(me.orgs, readBy: me.account.id, from: source, retry: retry) { key, result in
                switch result {
                case .success(let snapshot): read[key] = Team(snapshot: snapshot)
                case .failure(let error):
                    // A team that was read keeps its last answer, as the overview and the web client do.
                    if read[key] == nil || TeamFailure(error: error).signInEnded { failed[key] = TeamFailure(error: error) }
                }
            }
            lastRead = read
            sections = order.compactMap { read[$0].map(PeopleSection.init(team:)) }
            failures = failed.mapValues(\.reason)
            // A session that ended while the teams were being read shows as that, not as failures of each team.
            needsSignIn = failed.values.contains { $0.signInEnded }
            hasAnswered = true
            loading = .loaded
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            loading = .failed(Ja.Desk.signInEnded)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
            loading = before
        } catch {
            loading = .failed(DeskStore.reason(error))
        }
    }
}
