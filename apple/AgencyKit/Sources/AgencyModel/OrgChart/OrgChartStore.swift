import AgencyAPI
import Foundation
import Observation

/// Where the chart of units reads from: the home node's Client API. `NodeClient` is the real one.
public protocol OrgChartSource: TeamSnapshotSource {
    /// What the node says of itself, for the capability `orgChart`.
    func about() async throws -> About
    /// The org's chart of people and agents in units, as the node works it out; only a node that lists `orgChart` is asked.
    func orgChart(org: String) async throws -> OrgChartAnswer
}

extension NodeClient: OrgChartSource {}

/// What the tree of units draws from: the account's orgs, the chart of units of each org, and what each team's view says its members are doing.
@MainActor
@Observable
public final class OrgChartStore {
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
    public internal(set) var needsSignIn = false
    public private(set) var account: AccountRef?
    public private(set) var orgs: [OrgRef] = []

    @ObservationIgnored let source: any OrgChartSource
    @ObservationIgnored let retry: RetryPolicy
    @ObservationIgnored private let flight = SingleFlight()
    /// The `org/team` keys that have been read at least once, so that a team that was read keeps its last answer until it can be read again.
    private var memberStates: [String: MemberStates] = [:]
    /// The `org/team` keys whose first read is still going: a state that is not there for want of one is yet to come. A team whose read has finished, whatever it answered, is out of it for
    /// good, so that a team that cannot be read does not bring the placeholder back at every poll.
    private var statesPending: Set<String> = []
    /// The `org/team` keys that have been read once, with any outcome.
    private var statesAsked: Set<String> = []
    /// What is known of each org's chart of units; an org with no entry has not been asked.
    var chartStates: [String: ChartState] = [:]
    @ObservationIgnored var nodeAbout: About?
    /// The number of the latest read of each org's chart: an older read that finishes late says nothing.
    @ObservationIgnored var chartReads: [String: Int] = [:]
    @ObservationIgnored var chartTask: Task<Void, Never>?

    public init(source: any OrgChartSource, retry: RetryPolicy = .standard) {
        self.source = source
        self.retry = retry
    }

    // MARK: What the screen shows

    /// The org the tree draws before the viewer chooses one: the account's first.
    public var org: OrgRef? { orgs.first }

    /// What the teams of one org say its agents and people are doing, as the node joins them to the org's members. A member with no entry has no state to draw.
    public func memberStates(of org: String) -> MemberStates {
        memberStates.filter { $0.key.hasPrefix(org + "/") }.values.reduce(into: MemberStates()) { $0.merge($1) }
    }

    /// Whether a team of an org is still being read for the first time, so that a member's state may yet come: a state that is not there is then a placeholder. A team that has been read
    /// once, even to a failure, is not waited for again.
    public func isReadingStates(of org: String) -> Bool {
        statesPending.contains { $0.hasPrefix(org + "/") }
    }

    // MARK: Reading

    /// Reads again. A read already running is waited for, not repeated.
    public func refresh() async {
        await flight.run { await self.reload() }
    }

    private func reload() async {
        let before = loading
        loading = .loading
        do {
            let me = try await source.me()
            account = me.account
            orgs = me.orgs
            needsSignIn = false
            let keys = Set(me.orgs.flatMap { org in org.teams.map { TeamReader.key(org: org.id, team: $0.id) } })
            memberStates = memberStates.filter { keys.contains($0.key) }
            statesAsked = statesAsked.intersection(keys)
            statesPending = keys.subtracting(memberStates.keys).subtracting(statesAsked)
            async let chartsRead: Void = readCharts()
            await readTeams(of: me.orgs, readBy: me.account.id)
            await chartsRead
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

    private func readTeams(of orgs: [OrgRef], readBy account: String) async {
        await TeamReader.read(orgs, readBy: account, from: source, retry: retry) { key, result in
            statesPending.remove(key)
            statesAsked.insert(key)
            switch result {
            case .success(let snapshot):
                memberStates[key] = UnitMembers.states(from: [snapshot])
            case .failure(let error):
                // A team that was read keeps its last answer until it can be read again.
                if TeamFailure(error: error).signInEnded { needsSignIn = true }
            }
        }
    }
}
