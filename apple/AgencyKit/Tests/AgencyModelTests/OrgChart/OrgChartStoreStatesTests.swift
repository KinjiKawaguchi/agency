@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// Holds the reads of the teams until it is opened.
private actor Gate {
    private var isOpen = false
    private var waiting: [CheckedContinuation<Void, Never>] = []

    func wait() async {
        if isOpen { return }
        await withCheckedContinuation { waiting.append($0) }
    }

    func open() {
        isOpen = true
        for continuation in waiting { continuation.resume() }
        waiting = []
    }
}

private final class FakeUnits: OrgChartSource, @unchecked Sendable {
    private let lock = NSLock()
    var gate: Gate?
    private var snapshots: [String: TeamSnapshot] = [:]
    private var failing: Set<String> = []
    private var charts: [String: OrgChartAnswer] = [:]
    private var failingCharts: Set<String> = []
    private var me: Me

    init(me: Me) { self.me = me }

    func set(me: Me) { lock.withLock { self.me = me } }

    func set(_ snapshot: TeamSnapshot, for key: String) { lock.withLock { snapshots[key] = snapshot } }
    func fail(_ key: String) { lock.withLock { failing.insert(key) } }
    func recover(_ key: String) { lock.withLock { _ = failing.remove(key) } }
    func set(chart: OrgChartAnswer, for org: String) { lock.withLock { charts[org] = chart } }
    func chartFails(_ org: String, _ fails: Bool) { lock.withLock { if fails { failingCharts.insert(org) } else { failingCharts.remove(org) } } }

    func about() async throws -> About { About(capabilities: ["orgChart"]) }
    func orgDefinition(org: String) async throws -> OrgDefinition { OrgFixtures.acme }
    func me() async throws -> Me { lock.withLock { me } }

    func orgChart(org: String) async throws -> OrgChartAnswer {
        try lock.withLock {
            if failingCharts.contains(org) { throw NodeError.http(status: 500, message: nil) }
            return try charts[org].unwrap()
        }
    }

    func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot {
        await gate?.wait()
        return try lock.withLock {
            if failing.contains("\(org)/\(team)") { throw NodeError.http(status: 500, message: nil) }
            return try snapshots["\(org)/\(team)"].unwrap()
        }
    }
}

private extension Optional {
    func unwrap() throws -> Wrapped {
        guard let self else { throw NodeError.http(status: 404, message: nil) }
        return self
    }
}

/// What the teams' views say each member is doing, kept per team and joined per org, and when the tree of units is on offer (agency#1577).
@MainActor
@Suite("OrgChartStore: the states under the unit tree")
struct OrgChartStoreStatesTests {
    private let me = try! JSONDecoder().decode(Me.self, from: Data(#"""
    {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
    {"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"},{"id":"site","label":"Site","location":"local","viewer":"owner"}]},
    {"id":"lab","label":"Lab","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
    """#.utf8))

    private func snapshot(org: String, team: String, runtime: String, state: String, agent: String) -> TeamSnapshot {
        let person = #"{"id":"\#(runtime)","label":"\#(runtime)","kind":"agent","role":"member","state":"\#(state)","status":"","holding":[]}"#
        let json = #"{"view":{"org":"\#(org)","team":"\#(team)","label":"T","generatedAt":"2026-12-02T12:00:00Z","people":[\#(person)],"requests":[],"work":[],"epics":[]},"viewer":"owner","mine":[],"waitingOnViewer":[],"agentParties":[{"name":"\#(runtime)","id":"\#(agent)"}],"source":{"kind":"local"}}"#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private func chart(org: String, inUnits: Bool = true) -> OrgChartAnswer {
        let json = #"{"org":"\#(org)","label":"\#(org)","version":1,"head":null,"units":[{"id":"app","label":"App","parent":null,"head":null,"holds":{"people":0,"agents":1}}],"members":[],"shape":\#(inUnits ? 2 : 1)}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func source() -> FakeUnits {
        let source = FakeUnits(me: me)
        source.set(snapshot(org: "acme", team: "app", runtime: "swe-rt", state: "working", agent: "swe"), for: "acme/app")
        source.set(snapshot(org: "acme", team: "site", runtime: "qa-rt", state: "idle", agent: "qa"), for: "acme/site")
        source.set(snapshot(org: "lab", team: "app", runtime: "swe-rt", state: "away", agent: "swe"), for: "lab/app")
        source.set(chart: chart(org: "acme"), for: "acme")
        source.set(chart: chart(org: "lab"), for: "lab")
        return source
    }

    @Test("the states of an org are the teams' of that org, joined: an agent of another org with the same id is not taken for it")
    func joined() async {
        let store = OrgChartStore(source: source(), retry: .never)
        await store.refresh()
        let acme = store.memberStates(of: "acme")
        #expect(acme.agents == ["swe": .working, "qa": .idle], "both teams of the org, none of the other org's")
        #expect(store.memberStates(of: "lab").agents == ["swe": .away])
        #expect(store.memberStates(of: "none").agents.isEmpty)
    }

    @Test("a team that cannot be read keeps the states of its last answer; one never read has none, and the others are still drawn")
    func keepsLastAnswer() async {
        let source = source()
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        source.fail("acme/app")
        await store.refresh()
        #expect(store.memberStates(of: "acme").agents == ["swe": .working, "qa": .idle], "the last answer stays")
        let fresh = FakeUnits(me: me)
        fresh.set(snapshot(org: "acme", team: "site", runtime: "qa-rt", state: "idle", agent: "qa"), for: "acme/site")
        fresh.fail("acme/app")
        fresh.set(chart: chart(org: "acme"), for: "acme")
        let other = OrgChartStore(source: fresh, retry: .never)
        await other.refresh()
        #expect(other.memberStates(of: "acme").agents == ["qa": .idle], "a team never read has no state, and is not idle")
    }

    @Test("the states are read again with each read: a state that changes is the new one")
    func changes() async {
        let source = source()
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        source.set(snapshot(org: "acme", team: "app", runtime: "swe-rt", state: "idle", agent: "swe"), for: "acme/app")
        await store.refresh()
        #expect(store.memberStates(of: "acme").agents["swe"] == .idle)
    }

    @Test("while the teams are read for the first time a state that is not there is yet to come, and once they are read it is not")
    func reading() async throws {
        let source = source()
        let gate = Gate()
        source.gate = gate
        let store = OrgChartStore(source: source, retry: .never)
        #expect(!store.isReadingStates(of: "acme"), "nothing asked yet")
        let read = Task { await store.refresh() }
        var waited = 0
        while !store.isReadingStates(of: "acme") && waited < 300 {
            try await Task.sleep(for: .milliseconds(10))
            waited += 1
        }
        #expect(store.isReadingStates(of: "acme") && store.isReadingStates(of: "lab"), "the teams of each org are being read")
        #expect(!store.isReadingStates(of: "none"), "an org with no team has none to wait for")
        await gate.open()
        await read.value
        #expect(!store.isReadingStates(of: "acme") && !store.isReadingStates(of: "lab"))
    }

    @Test("a team's read is still being read until it answers, then the view; a team that never answered says why, and one the account does not list has no read")
    func teamRead() async throws {
        let source = source()
        let gate = Gate()
        source.gate = gate
        let store = OrgChartStore(source: source, retry: .never)
        #expect(store.teamRead(org: "acme", team: "app") == .loading, "nothing is known of the account's teams yet")
        let read = Task { await store.refresh() }
        var waited = 0
        while !store.isReadingStates(of: "acme") && waited < 300 {
            try await Task.sleep(for: .milliseconds(10))
            waited += 1
        }
        #expect(store.teamRead(org: "acme", team: "app") == .loading, "listed and not yet answered")
        await gate.open()
        await read.value
        guard case .ready(let team)? = store.teamRead(org: "acme", team: "app") else { Issue.record("the team was read"); return }
        #expect(team.view.team == "app")
        #expect(store.teamRead(org: "acme", team: "gone") == nil, "the account lists no such team")
        #expect(store.teamRead(org: "none", team: "app") == nil, "nor such an org")
    }

    @Test("a team that cannot be read and was never read is a failure with the client's own reason; a team that was read keeps its answer, and one that answers again is read")
    func teamReadFailure() async {
        let source = source()
        source.fail("acme/site")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        let expected = TeamFailure(error: NodeError.http(status: 500, message: nil))
        #expect(store.teamRead(org: "acme", team: "site") == .failed(expected))
        #expect(!expected.reason.isEmpty)
        source.fail("acme/app")
        await store.refresh()
        guard case .ready? = store.teamRead(org: "acme", team: "app") else { Issue.record("a team that was read keeps its last answer"); return }
        source.recover("acme/site")
        await store.refresh()
        guard case .ready? = store.teamRead(org: "acme", team: "site") else { Issue.record("a team that answers again is read"); return }
    }

    @Test("a team the account no longer has leaves no state behind")
    func dropped() async {
        let source = source()
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.memberStates(of: "acme").agents["qa"] == .idle)
        let oneTeam = try! JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
        {"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
        """#.utf8))
        source.set(me: oneTeam)
        await store.refresh()
        #expect(store.memberStates(of: "acme").agents == ["swe": .working], "the dropped team's agent has no state")
        #expect(store.memberStates(of: "lab").agents.isEmpty, "nor the dropped org's")
    }

    @Test("the tree of units is on offer once the chart of an org is read and is in units, and not before, nor when every org is written in departments")
    func offered() async {
        let source = source()
        source.set(chart: chart(org: "acme", inUnits: false), for: "acme")
        source.set(chart: chart(org: "lab", inUnits: false), for: "lab")
        let store = OrgChartStore(source: source, retry: .never)
        #expect(!store.hasUnits, "nothing is read yet")
        await store.refresh()
        #expect(!store.hasUnits && store.chart(of: "acme") == nil && store.chart(of: "lab") == nil, "orgs in departments have no tree")
        source.set(chart: chart(org: "acme"), for: "acme")
        await store.refresh()
        #expect(store.hasUnits && store.chart(of: "acme")?.units.map(\.id) == ["app"])
        // An org in units elsewhere in the account is enough, and the org chart page's own is not the one asked.
        source.set(chart: chart(org: "acme", inUnits: false), for: "acme")
        source.set(chart: chart(org: "lab"), for: "lab")
        let other = OrgChartStore(source: source, retry: .never)
        await other.refresh()
        #expect(other.hasUnits && other.chart(of: "acme") == nil && other.chart(of: "lab") != nil, "lab is in units though acme, the first org, is not")
    }

    @Test("an org the org chart page has not asked for is read when it is asked for here, the tree stays on offer while it is read, and no selection moves")
    func askedHere() async {
        let source = source()
        let acmeOnly = try! JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
        {"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
        """#.utf8))
        let both = me
        source.set(me: acmeOnly)
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        store.choose("acme")
        await store.chartSettled()
        source.set(me: both)
        await store.refresh()
        #expect(store.chart(of: "acme") != nil && store.chart(of: "lab") == nil, "the org chart page draws acme, so lab was never asked for")
        store.askForChartIfNeeded(of: "lab")
        #expect(store.hasUnits && store.org?.id == "acme", "the tree is on offer while lab is read, and the org chart page still draws acme")
        await store.chartSettled()
        #expect(store.chart(of: "lab")?.org == "lab" && store.org?.id == "acme")
        store.askForChartIfNeeded(of: "none")
        #expect(store.chartState(of: "none") == nil, "an org the account does not have is not asked for")
        store.askForChartIfNeeded(of: "acme")
        #expect(store.chartState(of: "acme") == .ready(chart(org: "acme")), "an org already read is not put back to loading")
    }

    @Test("the chart of an org the page of units asked for is read again at each refresh, and a read that failed is made good by the next one")
    func keptCurrent() async {
        let source = source()
        let acmeOnly = try! JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
        {"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
        """#.utf8))
        source.set(me: acmeOnly)
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        store.choose("acme")
        await store.chartSettled()
        source.set(me: me)
        await store.refresh()
        // The first read of lab fails: it stays failed until a refresh reads it again.
        source.chartFails("lab", true)
        store.askForChartIfNeeded(of: "lab")
        await store.chartSettled()
        guard case .failed? = store.chartState(of: "lab") else { Issue.record("not failed: \(String(describing: store.chartState(of: "lab")))"); return }
        source.chartFails("lab", false)
        await store.refresh()
        #expect(store.chartState(of: "lab") == .ready(chart(org: "lab")), "a failed read is made good by the next refresh, which is what the page's try again runs")
        // A chart that changes is followed, though the org chart page draws another org.
        let changed = try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(#"{"org":"lab","label":"Lab","version":2,"head":null,"units":[{"id":"core","label":"Core","parent":null,"head":null,"holds":{"people":0,"agents":0}}],"members":[],"shape":2}"#.utf8))
        source.set(chart: changed, for: "lab")
        await store.refresh()
        #expect(store.chart(of: "lab")?.units.map(\.id) == ["core"] && store.org?.id == "acme")
    }

    @Test("an org that was never asked for by the page is not read when it is not drawn")
    func notAskedNotRead() async {
        let source = source()
        let acmeOnly = try! JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
        {"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
        """#.utf8))
        source.set(me: acmeOnly)
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        store.choose("acme")
        await store.chartSettled()
        source.set(me: me)
        await store.refresh()
        #expect(store.chartState(of: "lab") == nil, "lab is neither drawn nor asked for")
    }

    @Test("a team that cannot be read does not bring the placeholder back at the next read")
    func failedTeamIsNotWaitedForAgain() async throws {
        let source = source()
        source.fail("acme/app")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(!store.isReadingStates(of: "acme"), "the first read is over, with a failure")
        let gate = Gate()
        source.gate = gate
        let read = Task { await store.refresh() }
        try await Task.sleep(for: .milliseconds(150))
        #expect(!store.isReadingStates(of: "acme"), "the failed team is not waited for again, nor the one that was read")
        await gate.open()
        await read.value
        #expect(!store.isReadingStates(of: "acme"))
    }

    @Test("the merge of two teams' states: a later answer for the same agent replaces, a person is kept under their team")
    func merge() {
        var states = MemberStates(agents: ["a": .idle], persons: ["app": ["ann": .working]])
        states.merge(MemberStates(agents: ["a": .away, "b": .idle], persons: ["app": ["bob": .idle], "site": ["ann": .away]]))
        #expect(states.agents == ["a": .away, "b": .idle])
        #expect(states.persons == ["app": ["ann": .working, "bob": .idle], "site": ["ann": .away]], "a team's people stay with their team")
    }
}
