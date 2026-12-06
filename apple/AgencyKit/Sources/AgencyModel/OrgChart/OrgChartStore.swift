import AgencyAPI
import Foundation
import Observation

/// Where the org chart reads from: the home node's Client API. `NodeClient` is the real one.
public protocol OrgChartSource: TeamSnapshotSource {
    func orgDefinition(org: String) async throws -> OrgDefinition
    /// What the node says of itself, for the capability `orgChart`.
    func about() async throws -> About
    /// The org's chart of people and agents in units, as the node works it out; only a node that lists `orgChart` is asked.
    func orgChart(org: String) async throws -> OrgChartAnswer
}

extension NodeClient: OrgChartSource {}

/// The org chart: every org of the account side by side, or one org, with the overview's signals on each team.
@MainActor
@Observable
public final class OrgChartStore {
    public enum Loading: Equatable, Sendable {
        case idle
        case loading
        case loaded
        case failed(String)
    }

    /// The value of the choice that draws every org in one chart.
    public static let all = "all"

    public private(set) var loading: Loading = .idle
    /// Whether a read has finished at least once. Set once and never reset: a refresh under way, a failed one or a cancelled one
    /// does not make the screen unread again, so an account with nothing in it keeps saying so instead of going back to bars.
    public private(set) var hasAnswered = false
    /// The Access session ended: the sign-in has to run again before anything else works.
    public internal(set) var needsSignIn = false
    public private(set) var account: AccountRef?
    public private(set) var orgs: [OrgRef] = []
    /// What was chosen: `all`, or an org's id. Several orgs and no choice draws every one.
    public private(set) var selection: String?
    /// The node the one-org chart is rooted at; `nil` for the org itself.
    public internal(set) var focus: ChartFocus?

    @ObservationIgnored let source: any OrgChartSource
    @ObservationIgnored let retry: RetryPolicy
    @ObservationIgnored private let flight = SingleFlight()
    private var definitions: [String: OrgDefinition] = [:]
    private var definitionFailed: Set<String> = []
    private var teams: [String: Team] = [:]
    /// The `org/team` keys of the teams that are still being read.
    private var teamsLoading: Set<String> = []
    /// What each team's view says its org's agents and people are doing, by `org/team`: a team that was read keeps its last answer until it can be read again.
    private var memberStates: [String: MemberStates] = [:]
    /// The `org/team` keys whose first read is still going: a state that is not there for want of one is yet to come. A team whose read has finished, whatever it answered, is out of it for
    /// good, so that a team that cannot be read does not bring the placeholder back at every poll.
    private var statesPending: Set<String> = []
    /// The `org/team` keys that have been read once, with any outcome.
    private var statesAsked: Set<String> = []
    /// Why the last read of a team failed, by `org/team`. It is said only while the team has no answer (`teamRead`): a team that was read keeps its last answer.
    private var teamFailures: [String: TeamFailure] = [:]
    /// What is known of each org's chart of people and agents; an org with no entry has not been asked.
    var chartStates: [String: ChartState] = [:]
    /// The units each org's chart draws folded; an org with no entry has the default fold until a unit is folded or opened.
    var folds: [String: Set<String>] = [:]
    @ObservationIgnored var nodeAbout: About?
    /// The number of the latest read of each org's chart: an older read that finishes late says nothing.
    @ObservationIgnored var chartReads: [String: Int] = [:]
    @ObservationIgnored var chartTask: Task<Void, Never>?
    /// The orgs whose chart the page of units asked for, which the org chart page may not draw: read at each refresh like the drawn ones.
    @ObservationIgnored var chartsOfOtherPages: Set<String> = []

    public init(source: any OrgChartSource, retry: RetryPolicy = .standard) {
        self.source = source
        self.retry = retry
    }

    // MARK: What the screen shows

    /// Every org is drawn when there are several and none is named; otherwise one org.
    public var isAll: Bool { orgs.count > 1 && (selection == nil || selection == Self.all) }

    /// The org drawn when one is: the one chosen, or the first.
    public var org: OrgRef? { orgs.first { $0.id == selection } ?? orgs.first }

    public var title: String {
        if let focusLabel { return focusLabel }
        return isAll ? Ja.OrgChart.allTitle : org.map { Ja.OrgChart.orgTitle($0.label) } ?? Ja.OrgChart.title
    }

    private var inputs: [OrgInput] {
        orgs.map { OrgInput(org: $0, definition: definitions[$0.id], failed: definitionFailed.contains($0.id)) }
    }

    /// What the teams of one org say its agents and people are doing, as the node joins them to the org's members. A member with no entry has no state to draw.
    public func memberStates(of org: String) -> MemberStates {
        memberStates.filter { $0.key.hasPrefix(org + "/") }.values.reduce(into: MemberStates()) { $0.merge($1) }
    }

    /// Whether a team of an org is still being read for the first time, so that a member's state may yet come: a state that is not there is then a placeholder. A team that has been read
    /// once, even to a failure, is not waited for again.
    public func isReadingStates(of org: String) -> Bool {
        statesPending.contains { $0.hasPrefix(org + "/") }
    }

    /// What is known of one team's view, for the unit page's state tab: its last answer once it was read (a copy included), why it could not be read when it never was, and still being
    /// read before that. `nil` for a team the account does not list, which is none of the viewer's.
    public func teamRead(org: String, team: String) -> TeamRead? {
        guard hasListed(org: org, team: team) else { return orgs.isEmpty && !hasAnswered ? .loading : nil }
        let key = TeamReader.key(org: org, team: team)
        if let read = teams[key] { return .ready(read) }
        return teamFailures[key].map(TeamRead.failed) ?? .loading
    }

    private func hasListed(org: String, team: String) -> Bool {
        orgs.first { $0.id == org }?.teams.contains { $0.id == team } == true
    }

    /// The chart of the one org drawn, when its definition has been read.
    var tree: OneOrgTree? {
        guard let account, let org, let definition = definitions[org.id] else { return nil }
        return OrgTreeBuilder.oneOrg(definition, teams: Array(teams.values), viewerAccount: account.id, focus: focus, loading: teamsLoading)
    }

    /// The tree as a list of lines, each with how deep it sits.
    public var rows: [OrgChartRow] {
        guard let account, !usesChart else { return [] }
        if isAll {
            let drawn = OrgTreeBuilder.allOrgs(inputs, teams: Array(teams.values), viewerAccount: account.id, loading: teamsLoading)
            return OrgChartRow.allOrgs(account: account.label, orgs: drawn, charted: chartedOrgs)
        }
        guard let org, let tree else { return [] }
        return OrgChartRow.oneOrg(label: org.label, orgID: org.id, tree: tree)
    }

    /// The one org's chart is focused on a department and it has nobody in it.
    public var isEmptyDepartment: Bool { tree.map { $0.department != nil && $0.children.isEmpty } ?? false }

    /// The org's definition could not be read, and none was read before: the chart of one org has nothing to draw.
    public var isOrgUnavailable: Bool { !isAll && org.map { definitionFailed.contains($0.id) && definitions[$0.id] == nil } == true }

    /// Whether the one org's chart is still waiting for its definition.
    public var isOrgLoading: Bool {
        !isAll && !usesChart && chartState == .unavailable && org.map { definitions[$0.id] == nil && !definitionFailed.contains($0.id) } == true
    }

    // MARK: Choosing

    public func choose(_ value: String) {
        guard value == Self.all ? orgs.count > 1 : orgs.contains(where: { $0.id == value }) else { return }
        selection = value
        focus = nil
        startReadingChart()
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
            if let selection, selection != Self.all, !me.orgs.contains(where: { $0.id == selection }) { self.selection = nil }
            needsSignIn = false
            let keys = Set(me.orgs.flatMap { org in org.teams.map { TeamReader.key(org: org.id, team: $0.id) } })
            teams = teams.filter { keys.contains($0.key) }
            memberStates = memberStates.filter { keys.contains($0.key) }
            statesAsked = statesAsked.intersection(keys)
            teamFailures = teamFailures.filter { keys.contains($0.key) }
            statesPending = keys.subtracting(teams.keys).subtracting(statesAsked)
            definitions = definitions.filter { id, _ in me.orgs.contains { $0.id == id } }
            teamsLoading = keys.subtracting(teams.keys)
            async let definitionsRead: Void = readDefinitions(of: me.orgs)
            async let chartRead: Void = readDrawnChart()
            await readTeams(of: me.orgs, readBy: me.account.id)
            await definitionsRead
            await chartRead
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
            teamsLoading.remove(key)
            statesPending.remove(key)
            statesAsked.insert(key)
            switch result {
            case .success(let snapshot):
                teams[key] = Team(snapshot: snapshot)
                memberStates[key] = UnitMembers.states(from: [snapshot])
            case .failure(let error):
                teamFailures[key] = TeamFailure(error: error)
                // A team that was read keeps its last answer until it can be read again.
                if TeamFailure(error: error).signInEnded { needsSignIn = true }
            }
        }
    }

    private func readDefinitions(of orgs: [OrgRef]) async {
        let (source, retry) = (source, retry)
        await withTaskGroup(of: (String, Result<OrgDefinition, Error>).self) { group in
            for org in orgs {
                group.addTask {
                    do { return (org.id, .success(try await retry.run { try await source.orgDefinition(org: org.id) })) }
                    catch { return (org.id, .failure(error)) }
                }
            }
            for await (id, result) in group {
                switch result {
                case .success(let definition):
                    definitions[id] = definition
                    definitionFailed.remove(id)
                case .failure(let error):
                    if error is CancellationError { continue }
                    // A definition that was read stays on screen; only an org never read says it cannot be.
                    if definitions[id] == nil { definitionFailed.insert(id) }
                    if TeamFailure(error: error).signInEnded { needsSignIn = true }
                }
            }
        }
    }
}
