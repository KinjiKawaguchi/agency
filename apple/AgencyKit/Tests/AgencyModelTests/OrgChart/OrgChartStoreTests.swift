@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeChart: OrgChartSource, @unchecked Sendable {
    private let lock = NSLock()
    private var meAnswer: Result<Me, Error>
    private var definitions: [String: Result<OrgDefinition, Error>] = [:]
    private var snapshots: [String: Result<TeamSnapshot, Error>] = [:]
    private var aboutAnswer: Result<About, Error> = .success(About(capabilities: []))
    private var charts: [String: Result<OrgChartAnswer, Error>] = [:]
    private var _chartCalls = 0
    private var _aboutCalls = 0
    private var heldChart: CheckedContinuation<Void, Never>?
    private var holdsNextChart = false

    init(me: Result<Me, Error>) { meAnswer = me }

    var chartCalls: Int { lock.withLock { _chartCalls } }
    var aboutCalls: Int { lock.withLock { _aboutCalls } }
    func set(about: Result<About, Error>) { lock.withLock { aboutAnswer = about } }
    func set(chart: Result<OrgChartAnswer, Error>, for org: String) { lock.withLock { charts[org] = chart } }
    /// The next chart read waits until `releaseChart()`, and answers with what is set when it is let go.
    func holdNextChart() { lock.withLock { holdsNextChart = true } }
    func releaseChart() { lock.withLock { let waiting = heldChart; heldChart = nil; return waiting }?.resume() }

    func about() async throws -> About {
        try lock.withLock { _aboutCalls += 1; return try aboutAnswer.get() }
    }

    func orgChart(org: String) async throws -> OrgChartAnswer {
        let holds = lock.withLock { _chartCalls += 1; let hold = holdsNextChart; holdsNextChart = false; return hold }
        // What a read answers is what was set when it started; a held one answers with that, however late it finishes.
        let answer = lock.withLock { charts[org] }
        if holds { await withCheckedContinuation { continuation in lock.withLock { heldChart = continuation } } }
        return try (answer ?? .failure(NodeError.http(status: 404, message: nil))).get()
    }

    func set(me: Result<Me, Error>) { lock.withLock { meAnswer = me } }
    func set(definition: Result<OrgDefinition, Error>, for org: String) { lock.withLock { definitions[org] = definition } }
    func set(_ snapshot: Result<TeamSnapshot, Error>, for key: String) { lock.withLock { snapshots[key] = snapshot } }

    func me() async throws -> Me { try lock.withLock { try meAnswer.get() } }

    func orgDefinition(org: String) async throws -> OrgDefinition {
        try lock.withLock { try (definitions[org] ?? .success(OrgFixtures.acme)).get() }
    }

    func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot {
        try lock.withLock {
            try (snapshots["\(org)/\(team)"] ?? .success(OverviewTeams.snapshot(org: org, team: team, people: [OverviewTeams.person("a", "working")], mine: team == "app" ? ["r-1", "r-2"] : []))).get()
        }
    }
}

private func me(_ json: String) -> Me { try! JSONDecoder().decode(Me.self, from: Data(json.utf8)) }
private let account = #""account":{"id":"alice","label":"ALICE","fingerprint":"f"},"funding":[]"#
private let team = #"{"id":"app","label":"App","location":"local","viewer":"owner"},{"id":"site","label":"Site","location":"local","viewer":"owner"}"#
private let twoOrgs = me(#"{\#(account),"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[\#(team)]},{"id":"lab","isRoot":true,"label":"Lab","teams":[]}]}"#)
private let oneOrg = me(#"{\#(account),"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[\#(team)]}]}"#)

@MainActor
@Suite("OrgChartStore")
struct OrgChartStoreTests {
    @Test("with several orgs and none chosen every one is drawn, under the account, the org first")
    func allOrgs() async {
        let store = OrgChartStore(source: FakeChart(me: .success(twoOrgs)), retry: .never)
        await store.refresh()
        #expect(store.loading == .loaded)
        #expect(store.isAll)
        #expect(store.title == "あなたのすべての組織")
        let rows = store.rows
        guard case .top(let kind, let name, _) = rows[0].content else { Issue.record("no top"); return }
        #expect([kind, name] == ["アカウント", "ALICE"])
        #expect(rows.map(\.depth).prefix(4) == [0, 1, 2, 3])
        if case .org(let node) = rows[1].content { #expect(node.mine == 2) } else { Issue.record("no org row") }
    }

    @Test("one org is drawn when the account has one, as its own chart, with the org at the top")
    func oneOrgOnly() async {
        let store = OrgChartStore(source: FakeChart(me: .success(oneOrg)), retry: .never)
        await store.refresh()
        #expect(!store.isAll)
        #expect(store.title == "Acme の組織")
        guard case .top(let kind, let name, _) = store.rows[0].content else { Issue.record("no top"); return }
        #expect([kind, name] == ["組織", "Acme"])
        #expect(store.rows.map(\.depth).max() == 3)
    }

    @Test("choosing an org draws its chart, choosing all goes back, and a choice that is not on offer changes nothing")
    func choosing() async {
        let store = OrgChartStore(source: FakeChart(me: .success(twoOrgs)), retry: .never)
        await store.refresh()
        store.choose("acme")
        #expect(!store.isAll)
        #expect(store.org?.id == "acme")
        store.choose("nowhere")
        #expect(store.selection == "acme")
        #expect(store.org?.id == "acme")
        store.choose(OrgChartStore.all)
        #expect(store.isAll)
        let single = OrgChartStore(source: FakeChart(me: .success(oneOrg)), retry: .never)
        await single.refresh()
        single.choose(OrgChartStore.all)
        #expect(!single.isAll)
    }

    @Test("focusing on a department draws it at the top with what is below it; choosing another org clears the focus")
    func focusing() async {
        let store = OrgChartStore(source: FakeChart(me: .success(oneOrg)), retry: .never)
        await store.refresh()
        store.go(to: ChartTarget(org: "acme", focus: .unit("engineering")))
        guard case .top(let kind, let name, let sub) = store.rows[0].content else { Issue.record("no top"); return }
        #expect([kind, name, sub ?? ""] == ["部署", "Engineering", "部長は Alice"])
        #expect(!store.isEmptyDepartment)
        store.go(to: ChartTarget(org: "acme", focus: .unit("platform")))
        #expect(store.rows.count == 2)
        store.go(to: ChartTarget(org: "acme"))
        #expect(store.rows.count > 5)
        let many = OrgChartStore(source: FakeChart(me: .success(twoOrgs)), retry: .never)
        await many.refresh()
        many.choose("acme")
        many.go(to: ChartTarget(org: "acme", focus: .unit("design")))
        many.choose("lab")
        #expect(many.focus == nil)
    }

    @Test("a department with nobody in it says so")
    func emptyDepartment() async {
        let source = FakeChart(me: .success(oneOrg))
        source.set(definition: .success(OrgFixtures.definition(#"{"org":"acme","label":"Acme","departments":[{"id":"empty","label":"Empty","parent":null,"head":null}],"people":[],"teams":[]}"#)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        store.go(to: ChartTarget(org: "acme", focus: .unit("empty")))
        #expect(store.isEmptyDepartment)
    }

    @Test("an org whose definition cannot be read is drawn as such, and the others are still drawn")
    func definitionFails() async {
        let source = FakeChart(me: .success(twoOrgs))
        source.set(definition: .failure(NodeError.http(status: 500, message: "boom")), for: "lab")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        let states = store.rows.compactMap { row -> OrgNode.State? in if case .org(let node) = row.content { node.state } else { nil } }
        #expect(states == [.ready, .failed])
    }

    @Test("the one org's chart says when its definition could not be read, and a definition read before stays")
    func definitionKept() async {
        let source = FakeChart(me: .success(oneOrg))
        source.set(definition: .failure(NodeError.http(status: 500, message: "boom")), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.isOrgUnavailable)
        #expect(store.rows.isEmpty)
        source.set(definition: .success(OrgFixtures.acme), for: "acme")
        await store.refresh()
        #expect(!store.isOrgUnavailable)
        source.set(definition: .failure(NodeError.http(status: 500, message: "boom")), for: "acme")
        await store.refresh()
        #expect(!store.isOrgUnavailable)
        #expect(!store.rows.isEmpty)
    }

    @Test("a team that cannot be read is a box that says so, and a team that was read keeps its last answer")
    func teamFails() async {
        let source = FakeChart(me: .success(oneOrg))
        source.set(.failure(NodeError.http(status: 500, message: "down")), for: "acme/site")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        let nodes = store.rows.compactMap { row -> TeamNode? in if case .team(let node) = row.content { node } else { nil } }
        #expect(nodes.map(\.place.id) == ["app", "site"])
        #expect(nodes[0].signals != nil)
        #expect(nodes[1].signals == nil)
        #expect(TeamBoxText(node: nodes[1]).unavailable == "このチームを読み込めませんでした")
        source.set(.failure(NodeError.http(status: 500, message: "down")), for: "acme/app")
        await store.refresh()
        let again = store.rows.compactMap { row -> TeamNode? in if case .team(let node) = row.content { node } else { nil } }
        #expect(again[0].signals != nil)
    }

    @Test("a team whose view is not ready is asked again, and is a box that says so only when it keeps failing")
    func notReady() async {
        let source = FakeChart(me: .success(oneOrg))
        source.set(.failure(NodeError.http(status: 503, message: "the board has not been read yet")), for: "acme/site")
        let store = OrgChartStore(source: source, retry: RetryPolicy(delays: [1, 2], wait: { _ in }))
        await store.refresh()
        let site = store.rows.compactMap { row -> TeamNode? in if case .team(let node) = row.content, node.id == "site" { node } else { nil } }.first
        #expect(site?.signals == nil)
        #expect(site?.isLoading == false)
    }

    @Test("an ended sign-in is a sign-in to run again; the account's orgs that change are followed")
    func signInAndChanges() async {
        let ended = OrgChartStore(source: FakeChart(me: .failure(NodeError.sessionExpired)), retry: .never)
        await ended.refresh()
        #expect(ended.needsSignIn)
        #expect(ended.loading == .failed(Ja.Desk.signInEnded))

        let source = FakeChart(me: .success(twoOrgs))
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        store.choose("lab")
        source.set(me: .success(oneOrg))
        await store.refresh()
        #expect(store.org?.id == "acme")
        #expect(!store.isAll)
    }

    @Test("one read at a time: a refresh asked while one runs waits for it")
    func oneReadAtATime() async {
        let store = OrgChartStore(source: FakeChart(me: .success(oneOrg)), retry: .never)
        async let first: Void = store.refresh()
        async let second: Void = store.refresh()
        _ = await (first, second)
        #expect(store.loading == .loaded)
    }
}

@Suite("Team box text")
struct TeamBoxTextTests {
    private func node(_ team: Team?, loading: Bool = false) -> TeamNode {
        OrgTreeBuilder.oneOrg(OrgFixtures.acme, teams: team.map { [$0] } ?? [], viewerAccount: "alice", loading: loading ? ["acme/app"] : [])
            .children.compactMap { child -> TeamNode? in
                if case .department(let department) = child { for case .team(let node) in department.children { return node } }
                return nil
            }.first!
    }

    @Test("a team waiting on the viewer says how many requests, in the overview's words, and how many work")
    func waiting() {
        let text = TeamBoxText(node: node(Teams.team()))
        #expect(text.waiting == "あなたを待っているリクエスト \(Teams.team().mine.count) 件")
        #expect(text.working == "メンバー 4 人のうち 2 人が作業中")
        #expect(text.tag == nil)
        #expect(text.unavailable == nil)
        #expect(text.oldData == nil)
    }

    @Test("a stuck team and an idle team carry the overview's tags")
    func tags() {
        let stuck = OverviewTeams.team(people: [OverviewTeams.person("a", "working")], work: [OverviewTeams.blocked("x#1", "external")])
        #expect(TeamBoxText(node: node(stuck)).tag == "止まっている")
        let idle = OverviewTeams.team(people: [OverviewTeams.person("a", "idle", status: "Nothing in Next")])
        #expect(TeamBoxText(node: node(idle)).tag == "動いていない")
        #expect(TeamBoxText(node: node(OverviewTeams.team())).working == "メンバーの報告がありません。")
    }

    @Test("a copy that could not be renewed carries the old-data mark, and a team that is loading says nothing is wrong")
    func marks() {
        let stale: [String: Any] = ["kind": "replica", "fetchedAt": "2026-11-24T10:00:00Z", "triedAt": "2026-11-24T12:00:00Z", "error": "refused"]
        #expect(TeamBoxText(node: node(OverviewTeams.team(source: stale))).oldData == "古いデータ")
        let fresh: [String: Any] = ["kind": "replica", "fetchedAt": "2026-11-24T10:00:00Z", "triedAt": "2026-11-24T10:00:00Z"]
        #expect(TeamBoxText(node: node(OverviewTeams.team(source: fresh))).oldData == nil)
        let loading = TeamBoxText(node: node(nil, loading: true))
        #expect(loading.unavailable == nil)
        #expect(loading.waiting == nil)
    }

    @Test("six faces, then how many more")
    func faces() {
        let many = OverviewTeams.team(people: (1...9).map { OverviewTeams.person("p\($0)", "working") })
        let text = TeamBoxText(node: node(many))
        #expect(text.faces.count == 6)
        #expect(text.more == "+3")
        #expect(TeamBoxText(node: node(OverviewTeams.team(people: [OverviewTeams.person("a", "idle")]))).more == nil)
    }
}

// MARK: The chart of people and agents

@MainActor
@Suite("The org chart: people and agents in units")
struct PeopleChartStoreTests {
    private let chart = try! OrgChartSample.answer()
    private let oneOrg = try! JSONDecoder().decode(Me.self, from: Data(#"""
    {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[]}]}
    """#.utf8))

    private func fake(capabilities: [String] = ["orgChart"]) -> FakeChart {
        let source = FakeChart(me: .success(oneOrg))
        source.set(about: .success(About(capabilities: capabilities)))
        source.set(chart: .success(chart), for: "acme")
        return source
    }

    @Test("a node that lists orgChart is asked for the chart, and its answer is what is drawn, not the org's definition")
    func drawn() async {
        let store = OrgChartStore(source: fake(), retry: .never)
        await store.refresh()
        #expect(store.chartState == .ready(chart) && store.usesChart)
        #expect(store.rows.isEmpty, "the chart of the definition is not drawn beside it")
        #expect(store.drawing?.areas.map(\.id) == ["product"])
    }

    /// An org whose teams the account reads, so that the definition's chart has agents to show.
    private let withTeams = try! JSONDecoder().decode(Me.self, from: Data(#"""
    {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
    """#.utf8))

    private func answer(shape: Int?) -> OrgChartAnswer {
        OrgChartAnswer(org: "acme", label: "Acme", version: 1, head: "alice", units: chart.units, members: chart.members, shape: shape)
    }

    private func facesOfTeams(_ store: OrgChartStore) -> [Int] {
        store.rows.compactMap { row in
            if case .team(let node) = row.content { node.agents.count } else { nil }
        }
    }

    @Test("an org the node says is in units (shape 2) is drawn from the chart, and nothing of the definition's chart beside it")
    func shapeTwo() async {
        let source = fake()
        source.set(chart: .success(answer(shape: 2)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.usesChart && store.drawing != nil && store.rows.isEmpty)
    }

    @Test("an org the node says is in departments (shape 1) is drawn from the definition, with the agents of each team as faces")
    func shapeOne() async {
        let source = FakeChart(me: .success(withTeams))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(answer(shape: 1)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.chartState == .unavailable && !store.usesChart && store.drawing == nil)
        #expect(facesOfTeams(store).contains { $0 > 0 }, "a team of the definition shows its agents")
    }

    /// The owner's two orgs: one written in units, where a team holds other teams, and one written in departments.
    private let twoShapes = try! JSONDecoder().decode(Me.self, from: Data(#"""
    {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
      {"id":"personal","label":"Personal","isRoot":true,"teams":[{"id":"agency-dev","label":"Agency 開発部","location":"local","viewer":"owner"},{"id":"seal","label":"リクエスト画面開発チーム","location":"local","viewer":"owner"}]},
      {"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
    """#.utf8))

    private func personalChart() -> OrgChartAnswer {
        let holds = ChartHolds(people: 1, agents: 1)
        let team = ChartTeam(node: "https://node.example")
        let units = [
            ChartUnit(id: "agency-dev", label: "Agency 開発部", head: "lead", team: team, holds: holds),
            ChartUnit(id: "seal", label: "リクエスト画面開発チーム", parent: "agency-dev", team: team, holds: holds),
            ChartUnit(id: "design", label: "デザイン", parent: "agency-dev", holds: holds),
        ]
        let members = [ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "agency-dev")]
        return OrgChartAnswer(org: "personal", label: "Personal", version: 32, units: units, members: members, shape: 2)
    }

    @Test("every org is drawn in its own shape: the one in units from the node's chart, with a team inside the team that holds it, and the other from its definition")
    func eachOrgInItsOwnShape() async {
        let source = FakeChart(me: .success(twoShapes))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(personalChart()), for: "personal")
        source.set(chart: .success(answer(shape: 1)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.isAll)
        #expect(store.chartState(of: "personal") == .ready(personalChart()) && store.chartState(of: "acme") == .unavailable)
        // The org in units: its row and the place of its chart, and nothing of its definition's departments and teams.
        let drawing = store.drawing(of: "personal")
        let parent = drawing?.areas.first { $0.id == "agency-dev" }
        #expect(drawing?.areas.map(\.id) == ["agency-dev"], "the teams under it are not beside it")
        #expect(parent?.children.map(\.id) == ["seal", "design"])
        #expect(parent?.children.map(\.unit.label) == ["リクエスト画面開発チーム", "デザイン"])
        let kinds = store.rows.map { row -> String in
            switch row.content {
            case .top: "top"
            case .org(let node): "org:\(node.id)"
            case .chart(let org): "chart:\(org)"
            case .department(let node): "department:\(node.id)"
            case .team(let node): "team:\(node.id)"
            case .person(let node): "person:\(node.id)"
            case .focusedTeam, .agent: "other"
            }
        }
        #expect(kinds.first == "top" && kinds.contains("org:personal") && kinds.contains("chart:personal"))
        #expect(kinds.filter { $0 == "team:agency-dev" || $0 == "team:seal" }.isEmpty, "the org in units has no team of the definition's chart")
        #expect(kinds.contains("org:acme") && !kinds.contains("chart:acme"), "the org in departments has no chart of its own")
        #expect(kinds.contains { $0.hasPrefix("team:") || $0.hasPrefix("department:") || $0.hasPrefix("person:") }, "the org in departments is drawn from its definition as before")
    }

    @Test("the chart of every org asks for the chart of each org, and an org not known to be in units is not drawn from its definition for a frame")
    func chartsAreAskedForInEveryMode() async {
        let source = FakeChart(me: .success(twoShapes))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(personalChart()), for: "personal")
        source.set(chart: .success(answer(shape: 1)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(source.chartCalls == 2, "one read of each org's chart")
        #expect(store.chartedOrgs == ["personal"])
        // Folding in the chart of every org is of that org.
        store.toggleFold("agency-dev", in: "personal")
        #expect(store.drawing(of: "personal")?.folded == ["agency-dev"])
        store.foldAll(false, in: "personal")
        #expect(store.drawing(of: "personal")?.folded.isEmpty == true)
    }

    @Test("choosing every org reads the chart of each org, not only the first: the last org's chart is read and is not left loading")
    func choosingAllReadsEveryChart() async {
        let source = FakeChart(me: .success(twoShapes))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(personalChart()), for: "personal")
        source.set(chart: .success(answer(shape: 1)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        store.choose("personal")
        await store.chartSettled()
        let before = source.chartCalls
        store.choose(OrgChartStore.all)
        await store.chartSettled()
        #expect(store.isAll)
        #expect(source.chartCalls - before == 2, "one read for each org that is drawn")
        #expect(store.chartState(of: "personal") == .ready(personalChart()) && store.chartState(of: "acme") == .unavailable, "the last org is read to its answer")
    }

    @Test("a node that does not say the shape of the org, as an older node does not, is drawn from the definition")
    func shapeMissing() async {
        let source = FakeChart(me: .success(withTeams))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(answer(shape: nil)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.chartState == .unavailable && !store.usesChart && store.drawing == nil)
        #expect(facesOfTeams(store).contains { $0 > 0 }, "a team of the definition shows its agents")
    }

    @Test("a shape the app does not know is not the units: the definition is drawn")
    func shapeUnknown() async {
        let source = fake()
        source.set(chart: .success(answer(shape: 3)), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.chartState == .unavailable && !store.rows.isEmpty)
    }

    @Test("choosing an org whose chart has not been asked is loading at once, and the definition's chart is not drawn in its place")
    func loading() async {
        let twoOrgs = try! JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
        {"id":"acme","label":"Acme","isRoot":true,"teams":[]},{"id":"beta","label":"Beta","isRoot":true,"teams":[]}]}
        """#.utf8))
        let source = FakeChart(me: .success(twoOrgs))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(chart), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        // Every org's chart was asked for when every org was drawn, so choosing one draws what was read, at once.
        #expect(store.isAll && store.chartState == nil)
        #expect(store.chartState(of: "acme") == .ready(chart) && store.chartState(of: "beta") == .unavailable)
        store.choose("acme")
        #expect(store.chartState == .ready(chart) && store.usesChart && store.rows.isEmpty)
    }

    @Test("while the chart of every org is being read, no org is drawn from its definition in its place")
    func loadingWhileAllAreDrawn() async {
        let twoOrgs = try! JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[
        {"id":"acme","label":"Acme","isRoot":true,"teams":[]},{"id":"beta","label":"Beta","isRoot":true,"teams":[]}]}
        """#.utf8))
        let source = FakeChart(me: .success(twoOrgs))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(chart), for: "acme")
        source.holdNextChart()
        let store = OrgChartStore(source: source, retry: .never)
        let reading = Task { await store.refresh() }
        await waitUntil { source.chartCalls == 1 }
        #expect(store.isAll && store.chartedOrgs == ["acme", "beta"], "not known to be in departments yet: no org is drawn from its definition")
        #expect(store.rows.allSatisfy { row in
            switch row.content {
            case .department, .team, .person: false
            default: true
            }
        })
        source.releaseChart()
        await reading.value
        #expect(store.chartedOrgs == ["acme"], "beta has no chart (404): it is drawn from its definition now")
    }

    @Test("a node without the capability is drawn from the definition, and is never asked for the chart")
    func withoutCapability() async {
        let source = fake(capabilities: ["budget"])
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.chartState == .unavailable && !store.usesChart)
        #expect(!store.rows.isEmpty)
        #expect(source.chartCalls == 0)
    }

    @Test("a node without /api/about, or one that answers 404 for the chart, is drawn from the definition too")
    func withoutRoutes() async {
        let noAbout = fake()
        noAbout.set(about: .failure(NodeError.http(status: 404, message: nil)))
        let first = OrgChartStore(source: noAbout, retry: .never)
        await first.refresh()
        #expect(first.chartState == .unavailable && !first.rows.isEmpty)
        let noRoute = fake()
        noRoute.set(chart: .failure(NodeError.http(status: 404, message: nil)), for: "acme")
        let second = OrgChartStore(source: noRoute, retry: .never)
        await second.refresh()
        #expect(second.chartState == .unavailable && !second.rows.isEmpty)
    }

    @Test("a chart that cannot be read is a failure on its own, with nothing drawn from the definition, and a chart that was read stays")
    func failure() async {
        let source = fake()
        source.set(chart: .failure(NodeError.http(status: 500, message: "boom")), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        guard case .failed? = store.chartState else { Issue.record("not failed: \(String(describing: store.chartState))"); return }
        #expect(store.rows.isEmpty && store.drawing == nil)
        source.set(chart: .success(chart), for: "acme")
        await store.refresh()
        #expect(store.chartState == .ready(chart))
        source.set(chart: .failure(NodeError.http(status: 500, message: "boom")), for: "acme")
        await store.refresh()
        #expect(store.chartState == .ready(chart), "a read that fails after an answer keeps the answer")
    }

    @Test("what the node says of itself is asked once, not at every read")
    func aboutOnce() async {
        let source = fake()
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        await store.refresh()
        #expect(source.aboutCalls == 1 && source.chartCalls == 2)
    }

    @Test("a unit is folded and opened by tapping it, every unit is open at first, and all can be folded or opened at once")
    func folding() async {
        let store = OrgChartStore(source: fake(), retry: .never)
        await store.refresh()
        func isFolded(_ id: String) -> Bool? {
            func find(_ areas: [ChartArea]) -> Bool? {
                for area in areas { if area.id == id { return area.isFolded }; if let inside = find(area.children) { return inside } }
                return nil
            }
            return find(store.drawing?.areas ?? [])
        }
        #expect(isFolded("web") == false && isFolded("dev") == false)
        store.toggleFold("web")
        #expect(isFolded("web") == true)
        store.toggleFold("dev")
        #expect(isFolded("dev") == true && isFolded("web") == nil)
        store.toggleFold("dev")
        #expect(isFolded("dev") == false && isFolded("web") == true, "the fold is kept as it was left")
        store.foldAll(true)
        #expect(store.drawing?.isAllFolded == true && isFolded("product") == true)
        store.foldAll(false)
        #expect(store.drawing?.isNoneFolded == true)
    }

    @Test("an older read that finishes after a newer one says nothing")
    func staleRead() async {
        let source = fake()
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        let newer = OrgChartAnswer(org: "acme", label: "Acme", version: 15, head: "alice", units: chart.units, members: chart.members, shape: 2)
        source.holdNextChart()
        store.choose("acme")
        await waitUntil { source.chartCalls >= 2 }
        source.set(chart: .success(newer), for: "acme")
        await store.refresh()
        #expect(store.chartState == .ready(newer))
        source.releaseChart()
        await store.chartSettled()
        #expect(store.chartState == .ready(newer), "the held read, started first, is older than the one that has answered")
    }

    @Test("an ended sign-in while the chart is asked for asks for a new sign-in")
    func signInEnded() async {
        let source = fake()
        source.set(chart: .failure(NodeError.sessionExpired), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.needsSignIn)
    }
}

// MARK: The chart is one recursive view

@MainActor
@Suite("The org chart: a tap on a node roots the chart at it")
struct ChartFocusStoreTests {
    private let chart = try! OrgChartSample.answer()
    private let withTeams = try! JSONDecoder().decode(Me.self, from: Data(#"""
    {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
    """#.utf8))

    /// A node that gives the chart in units.
    private func inUnits(_ me: Me? = nil) -> FakeChart {
        let source = FakeChart(me: .success(me ?? withTeams))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        source.set(chart: .success(chart), for: "acme")
        return source
    }

    /// A node that does not: the chart is drawn from the org's definition.
    private func inDepartments() -> FakeChart {
        let source = FakeChart(me: .success(withTeams))
        source.set(about: .success(About(capabilities: [])))
        return source
    }

    private func read(_ source: FakeChart) async -> OrgChartStore {
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        return store
    }

    private func labels(_ store: OrgChartStore) -> [String] { store.crumbs.map(\.label) }

    @Test("in units: the org, then a department, then a team, then back up the breadcrumb, each the root of the same chart")
    func orgDepartmentTeamBack() async throws {
        let store = await read(inUnits())
        #expect(store.focus == nil && store.crumbs.isEmpty && store.drawing?.root.role == .organization && store.title == "Acme の組織")

        store.go(to: ChartTarget(org: "acme", focus: .unit("dev")))
        #expect(store.drawing?.root.role == .department && store.drawing?.root.label == "Development" && store.title == "Development")
        #expect(store.drawing?.areas.map(\.id) == ["app", "web"])
        #expect(labels(store) == ["Acme", "Product", "Development"] && store.crumbs.map(\.isHere) == [false, false, true])

        store.go(to: ChartTarget(org: "acme", focus: .unit("web")))
        #expect(store.drawing?.root.role == .team && store.drawing?.areas.isEmpty == true)
        #expect(store.drawing?.orgNodes.map(\.id) == ["web/dev-lead", "web/carol"], "a team's children are its people and its agents")
        #expect(labels(store) == ["Acme", "Product", "Development", "Web"])

        store.open(try #require(store.crumbs.dropLast().last))
        #expect(store.focus == .unit("dev") && store.drawing?.root.label == "Development")
        store.open(try #require(store.crumbs.first))
        #expect(store.focus == nil && store.crumbs.isEmpty && store.drawing?.root.role == .organization)
        #expect(store.drawing?.areas.map(\.id) == ["product"], "back at the whole org, the whole chart")
    }

    @Test("in units a team is a unit: a focus on a team names the unit, and the focus is kept when the chart is read again")
    func teamIsAUnitAndFocusIsKept() async {
        let store = await read(inUnits())
        store.go(to: ChartTarget(org: "acme", focus: .team("web")))
        #expect(store.drawing?.root.role == .team && store.drawing?.root.label == "Web")
        await store.refresh()
        #expect(store.focus == .team("web") && store.drawing?.root.label == "Web" && labels(store).last == "Web")
    }

    @Test("a node the org does not have says so, draws nothing but the way back, and the way back is the org")
    func missingInUnits() async {
        let store = await read(inUnits())
        store.go(to: ChartTarget(org: "acme", focus: .unit("nowhere")))
        #expect(store.isFocusMissing && store.drawing == nil && store.title == "Acme の組織")
        #expect(labels(store) == ["Acme"])
        store.go(to: ChartTarget(org: "acme"))
        #expect(!store.isFocusMissing && store.drawing?.root.role == .organization)
    }

    @Test("a focus asked before the chart is read says nothing is missing, and draws it when it arrives")
    func focusBeforeTheChart() async {
        let source = inUnits()
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        source.set(chart: .success(chart), for: "acme")
        store.go(to: ChartTarget(org: "acme", focus: .unit("app")))
        await store.refresh()
        #expect(!store.isFocusMissing && store.drawing?.root.label == "App" && store.drawing?.root.role == .team)
    }

    @Test("in departments: the org, then a department, then a team, then back; a team's own are its agents under its box")
    func inDepartmentsOrgDepartmentTeamBack() async throws {
        let store = await read(inDepartments())
        #expect(store.chartState == .unavailable && store.focus == nil && store.crumbs.isEmpty)

        store.go(to: ChartTarget(org: "acme", focus: .unit("engineering")))
        #expect(store.title == "Engineering" && labels(store) == ["Acme", "Engineering"])
        guard case .top(let kind, let name, _) = store.rows[0].content else { Issue.record("no top"); return }
        #expect([kind, name] == ["部署", "Engineering"])

        store.go(to: ChartTarget(org: "acme", focus: .team("app")))
        #expect(store.title == "App" && labels(store) == ["Acme", "Engineering", "App"])
        guard case .focusedTeam(let team) = store.rows[0].content else { Issue.record("no team at the top"); return }
        #expect(team.id == "app")
        let below = Array(store.rows.dropFirst())
        #expect(!below.isEmpty && below.allSatisfy { if case .agent = $0.content { $0.depth == 1 && $0.target == nil } else { false } })
        #expect(below.count == team.agents.count)

        store.open(try #require(store.crumbs.dropLast().last))
        #expect(store.focus == .unit("engineering") && store.drawing == nil)
        store.open(try #require(store.crumbs.first))
        #expect(store.focus == nil && store.crumbs.isEmpty && store.rows.count > 5)
    }

    @Test("in departments a node the org does not have is missing too, a department is not a team, and a team is not a department")
    func missingInDepartments() async {
        let store = await read(inDepartments())
        for missing in [ChartFocus.unit("nowhere"), .team("nowhere"), .team("engineering"), .unit("app")] {
            store.go(to: ChartTarget(org: "acme", focus: missing))
            #expect(store.isFocusMissing, "\(missing)")
            #expect(labels(store) == ["Acme"], "\(missing)")
        }
        store.go(to: ChartTarget(org: "acme"))
        #expect(!store.isFocusMissing)
    }

    @Test("a row of the chart of every org goes to its node: an org, a department, a team; a person goes nowhere")
    func rowsHaveTargets() async {
        let store = await read(inDepartments())
        let source = FakeChart(me: .success(try! JSONDecoder().decode(Me.self, from: Data(#"""
        {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]},{"id":"lab","label":"Lab","isRoot":true,"teams":[]}]}
        """#.utf8))))
        let all = await read(source)
        #expect(all.isAll)
        let targets = all.rows.compactMap(\.target)
        #expect(targets.contains(ChartTarget(org: "acme")) && targets.contains(ChartTarget(org: "lab")))
        #expect(targets.contains(ChartTarget(org: "acme", focus: .unit("engineering"))) && targets.contains(ChartTarget(org: "acme", focus: .team("app"))))
        #expect(all.rows.allSatisfy { row in if case .person = row.content { row.target == nil } else { true } })
        #expect(store.rows.compactMap(\.target).contains(ChartTarget(org: "acme", focus: .team("app"))))

        all.go(to: ChartTarget(org: "acme", focus: .team("app")))
        #expect(!all.isAll && all.org?.id == "acme" && all.focus == .team("app"))
        await all.chartSettled()
        #expect(labels(all) == ["Acme", "Engineering", "App"], "the choice of org above says which org it is")
        all.open(all.crumbs[0])
        #expect(!all.isAll && all.focus == nil && all.crumbs.isEmpty)
        all.choose(OrgChartStore.all)
        #expect(all.isAll && all.crumbs.isEmpty)
    }

    @Test("an org the account does not have is not gone to, and choosing another org leaves the focus behind")
    func otherOrgs() async {
        let store = await read(inUnits())
        store.go(to: ChartTarget(org: "acme", focus: .unit("dev")))
        store.go(to: ChartTarget(org: "elsewhere", focus: .unit("x")))
        #expect(store.focus == .unit("dev") && store.org?.id == "acme")
        store.choose("acme")
        #expect(store.focus == nil)
    }

    @Test("folding all below a focus folds what is drawn and keeps what is not, and opening all does the same")
    func foldingBelowTheFocus() async {
        let store = await read(inUnits())
        store.toggleFold("studio")
        store.go(to: ChartTarget(org: "acme", focus: .unit("dev")))
        store.foldAll(true)
        #expect(store.drawing?.isAllFolded == true && store.drawing?.folded == ["app", "web"])
        store.foldAll(false)
        #expect(store.drawing?.isNoneFolded == true)
        store.go(to: ChartTarget(org: "acme"))
        #expect(store.drawing?.folded == ["studio"], "what was folded outside the focus stays folded")
    }
}
