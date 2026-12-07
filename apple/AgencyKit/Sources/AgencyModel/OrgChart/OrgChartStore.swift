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
    /// The orgs of the account: `loading` until the first read has answered, then the orgs. A refresh under way, a failed one or a cancelled one does not take them back
    /// (a failed one is the same orgs with `refreshFailed`), so an account with nothing in it keeps saying so instead of going back to bars.
    public private(set) var orgsRead: Reading<[OrgRef], String> = .loading
    /// Whether a read of the account is under way now.
    public private(set) var isReading = false
    /// The Access session ended: the sign-in has to run again before anything else works.
    public internal(set) var needsSignIn = false
    public private(set) var account: AccountRef?
    public var orgs: [OrgRef] { orgsRead.whole ?? [] }

    /// Why the last read of the account failed, in words: it has not been read, or it has and a refresh failed. `nil` when the last read worked.
    public var failureReason: String? {
        switch orgsRead {
        case .unreadable(let failures): failures.first?.why
        case .complete(_, let refreshFailed): refreshFailed
        case .loading, .partial: nil
        }
    }

    @ObservationIgnored let source: any OrgChartSource
    @ObservationIgnored let retry: RetryPolicy
    @ObservationIgnored private let flight = SingleFlight()
    /// The `org/team` keys that have been read at least once, so that a team that was read keeps its last answer until it can be read again.
    private var memberStates: [String: MemberStates] = [:]
    /// The last view of each team that was read, by `org/team`: what a member's page says of their presence and of the requests that hold them up.
    private var snapshots: [String: TeamSnapshot] = [:]
    /// The `org/team` keys whose first read is still going: a state that is not there for want of one is yet to come. A team whose read has finished, whatever it answered, is out of it for
    /// good, so that a team that cannot be read does not bring the placeholder back at every poll.
    private var statesPending: Set<String> = []
    /// The `org/team` keys that have been read once, with any outcome.
    private var statesAsked: Set<String> = []
    /// Why the last read of a team failed, by `org/team`. It is said only while the team has no answer (`teamRead`): a team that was read keeps its last answer.
    private var teamFailures: [String: TeamFailure] = [:]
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

    /// The views of the teams of an org that have been read, in the order of their keys.
    public func snapshots(of org: String) -> [TeamSnapshot] {
        snapshots.filter { $0.key.hasPrefix(org + "/") }.sorted { $0.key < $1.key }.map(\.value)
    }

    /// How each team of an org stands, in the order the account lists them: its view, or that its first read is going, or that it could not be read (and none was kept).
    public func teamReads(of org: String) -> [TeamReadState] {
        guard let ref = orgs.first(where: { $0.id == org }) else { return [] }
        return ref.teams.map { team in
            let key = TeamReader.key(org: org, team: team.id)
            if let snapshot = snapshots[key] { return TeamReadState(team: team, read: .ready(snapshot)) }
            return TeamReadState(team: team, read: statesAsked.contains(key) ? .failed : .loading)
        }
    }

    /// Whether a team of an org is still being read for the first time, so that a member's state may yet come: a state that is not there is then a placeholder. A team that has been read
    /// once, even to a failure, is not waited for again.
    public func isReadingStates(of org: String) -> Bool {
        statesPending.contains { $0.hasPrefix(org + "/") }
    }

    /// What is known of one team's view, for the unit page's state tab: its last answer once it was read (a copy included), why it could not be read when it never was, and still being
    /// read before that. `nil` for a team the account does not list, which is none of the viewer's.
    public func teamRead(org: String, team: String) -> TeamRead? {
        guard hasListed(org: org, team: team) else {
            if case .loading = orgsRead { return .loading }
            return nil
        }
        let key = TeamReader.key(org: org, team: team)
        if let snapshot = snapshots[key] { return .ready(Team(snapshot: snapshot)) }
        return teamFailures[key].map(TeamRead.failed) ?? .loading
    }

    private func hasListed(org: String, team: String) -> Bool {
        orgs.first { $0.id == org }?.teams.contains { $0.id == team } == true
    }

    // MARK: Reading

    /// Reads again. A read already running is waited for, not repeated.
    public func refresh() async {
        await flight.run { await self.reload() }
    }

    private func reload() async {
        isReading = true
        defer { isReading = false }
        do {
            let me = try await source.me()
            account = me.account
            orgsRead = .complete(me.orgs)
            needsSignIn = false
            let keys = Set(me.orgs.flatMap { org in org.teams.map { TeamReader.key(org: org.id, team: $0.id) } })
            memberStates = memberStates.filter { keys.contains($0.key) }
            snapshots = snapshots.filter { keys.contains($0.key) }
            statesAsked = statesAsked.intersection(keys)
            teamFailures = teamFailures.filter { keys.contains($0.key) }
            statesPending = keys.subtracting(memberStates.keys).subtracting(statesAsked)
            async let chartsRead: Void = readCharts()
            await readTeams(of: me.orgs, readBy: me.account.id)
            await chartsRead
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            orgsRead = failed(Ja.Desk.signInEnded)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            orgsRead = failed(DeskStore.reason(error))
        }
    }

    /// The orgs after a read that failed: the orgs that were read stay, with the reason, and an account never read is unreadable.
    private func failed(_ reason: String) -> Reading<[OrgRef], String> {
        orgsRead.whole.map { .complete($0, refreshFailed: reason) } ?? .unreadable(failures: [ReadFailure(why: reason)])
    }

    private func readTeams(of orgs: [OrgRef], readBy account: String) async {
        await TeamReader.read(orgs, readBy: account, from: source, retry: retry) { key, result in
            statesPending.remove(key)
            statesAsked.insert(key)
            switch result {
            case .success(let snapshot):
                memberStates[key] = UnitMembers.states(from: [snapshot])
                snapshots[key] = snapshot
            case .failure(let error):
                teamFailures[key] = TeamFailure(error: error)
                // A team that was read keeps its last answer until it can be read again.
                if TeamFailure(error: error).signInEnded { needsSignIn = true }
            }
        }
    }
}
