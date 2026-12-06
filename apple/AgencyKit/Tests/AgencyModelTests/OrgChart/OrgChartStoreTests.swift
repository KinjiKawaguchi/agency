@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeChart: OrgChartSource, @unchecked Sendable {
    private let lock = NSLock()
    private var meAnswer: Result<Me, Error>
    private var aboutAnswer: Result<About, Error> = .success(About(capabilities: []))
    private var charts: [String: Result<OrgChartAnswer, Error>] = [:]
    private var _chartCalls = 0
    private var _aboutCalls = 0
    private var heldCharts: [String: CheckedContinuation<Void, Never>] = [:]
    private var holdsNextChart: Set<String> = []

    init(me: Result<Me, Error>) { meAnswer = me }

    var chartCalls: Int { lock.withLock { _chartCalls } }
    var aboutCalls: Int { lock.withLock { _aboutCalls } }
    func set(about: Result<About, Error>) { lock.withLock { aboutAnswer = about } }
    func set(chart: Result<OrgChartAnswer, Error>, for org: String) { lock.withLock { charts[org] = chart } }
    func set(me: Result<Me, Error>) { lock.withLock { meAnswer = me } }
    /// The next read of the org's chart waits until `releaseChart(of:)`.
    func holdNextChart(of org: String) { lock.withLock { _ = holdsNextChart.insert(org) } }
    func releaseChart(of org: String) { lock.withLock { heldCharts.removeValue(forKey: org) }?.resume() }
    func isHolding(_ org: String) -> Bool { lock.withLock { heldCharts[org] != nil } }

    func about() async throws -> About {
        try lock.withLock { _aboutCalls += 1; return try aboutAnswer.get() }
    }

    func orgChart(org: String) async throws -> OrgChartAnswer {
        let holds = lock.withLock { _chartCalls += 1; return holdsNextChart.remove(org) != nil }
        // What a read answers is what was set when it started; a held one answers with that, however late it finishes.
        let answer = lock.withLock { charts[org] }
        if holds { await withCheckedContinuation { continuation in lock.withLock { heldCharts[org] = continuation } } }
        return try (answer ?? .failure(NodeError.http(status: 404, message: nil))).get()
    }

    func me() async throws -> Me { try lock.withLock { try meAnswer.get() } }

    func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot {
        TeamSnapshots.snapshot(org: org, team: team, people: [TeamSnapshots.person("a", "working")])
    }
}

private func me(_ json: String) -> Me { try! JSONDecoder().decode(Me.self, from: Data(json.utf8)) }
private let account = #""account":{"id":"alice","label":"ALICE","fingerprint":"f"},"funding":[]"#
private let teams = #"{"id":"app","label":"App","location":"local","viewer":"owner"},{"id":"site","label":"Site","location":"local","viewer":"owner"}"#
private let twoOrgs = me(#"{\#(account),"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[\#(teams)]},{"id":"lab","isRoot":true,"label":"Lab","teams":[]}]}"#)
private let oneOrg = me(#"{\#(account),"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[\#(teams)]}]}"#)

/// The chart of people and agents in units: what the tree of units draws, asked of a node that lists `orgChart`.
@MainActor
@Suite("The chart of units")
struct OrgChartStoreTests {
    private let chart = try! OrgChartSample.answer()

    private func fake(capabilities: [String] = ["orgChart"], me: Me = oneOrg) -> FakeChart {
        let source = FakeChart(me: .success(me))
        source.set(about: .success(About(capabilities: capabilities)))
        source.set(chart: .success(chart), for: "acme")
        return source
    }

    private func answer(shape: Int?) -> OrgChartAnswer {
        OrgChartAnswer(org: "acme", label: "Acme", version: 1, head: "alice", units: chart.units, members: chart.members, shape: shape)
    }

    @Test("the chart of every org of the account is read, and read again at each refresh")
    func everyOrg() async {
        let source = fake(me: twoOrgs)
        source.set(chart: .success(answer(shape: 2)), for: "lab")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.orgs.map(\.id) == ["acme", "lab"])
        #expect(store.chartState(of: "acme") == .ready(chart) && store.chartState(of: "lab") == .ready(answer(shape: 2)))
        #expect(source.chartCalls == 2)
        await store.refresh()
        #expect(source.chartCalls == 4)
    }

    @Test("an org that is not read yet says loading when the page asks for it, and an org the account does not have is never asked")
    func asked() async {
        let source = fake(me: twoOrgs)
        let store = OrgChartStore(source: source, retry: .never)
        #expect(store.chartState(of: "acme") == nil, "before the account is read there is no org to ask for")
        await store.refresh()
        store.askForChartIfNeeded(of: "elsewhere")
        #expect(store.chartState(of: "elsewhere") == nil)
        let before = source.chartCalls
        store.askForChartIfNeeded(of: "acme")
        #expect(store.chartState(of: "acme") == .ready(chart) && source.chartCalls == before, "an org already read is not put back to loading")
    }

    @Test("an org the node says is in units (shape 2) has its chart; one in departments (shape 1), with no shape, or with a shape the app does not know has none to draw")
    func shapes() async {
        for (shape, isUnits) in [(2, true), (1, false), (nil, false), (9, false)] as [(Int?, Bool)] {
            let source = fake()
            source.set(chart: .success(answer(shape: shape)), for: "acme")
            let store = OrgChartStore(source: source, retry: .never)
            await store.refresh()
            #expect((store.chart(of: "acme") != nil) == isUnits, "shape \(String(describing: shape))")
            #expect(store.hasUnits == isUnits)
            if !isUnits { #expect(store.chartState(of: "acme") == .unavailable) }
        }
    }

    @Test("a node without the capability has none to draw, and is never asked for the chart")
    func withoutCapability() async {
        let source = fake(capabilities: ["budget"])
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.chartState(of: "acme") == .unavailable && !store.hasUnits)
        #expect(source.chartCalls == 0)
    }

    @Test("a node without /api/about, or one that answers 404 for the chart, has none to draw")
    func withoutRoutes() async {
        let noAbout = fake()
        noAbout.set(about: .failure(NodeError.http(status: 404, message: nil)))
        let first = OrgChartStore(source: noAbout, retry: .never)
        await first.refresh()
        #expect(first.chartState(of: "acme") == .unavailable)
        let noRoute = fake()
        noRoute.set(chart: .failure(NodeError.http(status: 404, message: nil)), for: "acme")
        let second = OrgChartStore(source: noRoute, retry: .never)
        await second.refresh()
        #expect(second.chartState(of: "acme") == .unavailable)
    }

    @Test("a chart that cannot be read is a failure of its own, and a chart that was read stays")
    func failure() async {
        let source = fake()
        source.set(chart: .failure(NodeError.http(status: 500, message: "boom")), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        guard case .failed? = store.chartState(of: "acme") else { Issue.record("not failed: \(String(describing: store.chartState(of: "acme")))"); return }
        source.set(chart: .success(chart), for: "acme")
        await store.refresh()
        #expect(store.chartState(of: "acme") == .ready(chart))
        source.set(chart: .failure(NodeError.http(status: 500, message: "boom")), for: "acme")
        await store.refresh()
        #expect(store.chartState(of: "acme") == .ready(chart), "a read that fails after an answer keeps the answer")
    }

    @Test("what the node says of itself is asked once, not at every read")
    func aboutOnce() async {
        let source = fake()
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        await store.refresh()
        #expect(source.aboutCalls == 1 && source.chartCalls == 2)
    }

    @Test("an older read that finishes after a newer one says nothing")
    func staleRead() async {
        func lab(version: Int) -> OrgChartAnswer {
            OrgChartAnswer(org: "lab", label: "Lab", version: version, head: "alice", units: chart.units, members: chart.members, shape: 2)
        }
        let source = fake(me: oneOrg)
        source.set(chart: .success(lab(version: 1)), for: "lab")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        // The account gains an org: the refresh that learns of it is held at the first org, and the page asks for the new one meanwhile.
        source.set(me: .success(twoOrgs))
        source.holdNextChart(of: "acme")
        source.holdNextChart(of: "lab")
        let refresh = Task { await store.refresh() }
        await waitUntil { source.isHolding("acme") }
        store.askForChartIfNeeded(of: "lab")
        await waitUntil { source.isHolding("lab") }
        source.set(chart: .success(lab(version: 15)), for: "lab")
        source.releaseChart(of: "acme")
        await refresh.value
        #expect(store.chartState(of: "lab") == .ready(lab(version: 15)))
        source.releaseChart(of: "lab")
        await store.chartSettled()
        #expect(store.chartState(of: "lab") == .ready(lab(version: 15)), "the held read, started first, is older than the one that has answered")
    }

    @Test("an ended sign-in is a sign-in to run again, while the account or the chart is asked for")
    func signInEnded() async {
        let ended = OrgChartStore(source: FakeChart(me: .failure(NodeError.sessionExpired)), retry: .never)
        await ended.refresh()
        #expect(ended.needsSignIn)
        #expect(ended.orgsRead == .unreadable(failures: [ReadFailure(why: Ja.Desk.signInEnded)]) && ended.failureReason == Ja.Desk.signInEnded)
        let source = fake()
        source.set(chart: .failure(NodeError.sessionExpired), for: "acme")
        let store = OrgChartStore(source: source, retry: .never)
        await store.refresh()
        #expect(store.needsSignIn)
    }

    @Test("the account's orgs that change are followed, and one read runs at a time")
    func followsTheAccount() async {
        let source = fake(me: twoOrgs)
        let store = OrgChartStore(source: source, retry: .never)
        async let first: Void = store.refresh()
        async let second: Void = store.refresh()
        _ = await (first, second)
        #expect(store.orgsRead.whole != nil && store.failureReason == nil && store.orgs.count == 2)
        source.set(me: .success(oneOrg))
        await store.refresh()
        #expect(store.orgs.map(\.id) == ["acme"])
    }

    @Test("a refresh that fails after the orgs were read keeps them and says why; one that fails first has nothing to keep; a cancelled read says nothing")
    func failedRefreshKeepsTheOrgs() async {
        let source = FakeChart(me: .failure(NodeError.http(status: 503, message: "down")))
        source.set(about: .success(About(capabilities: ["orgChart"])))
        let store = OrgChartStore(source: source, retry: .never)
        #expect(store.orgsRead == .loading && store.failureReason == nil && store.orgs.isEmpty)
        await store.refresh()
        guard case .unreadable = store.orgsRead else { Issue.record("not unreadable: \(store.orgsRead)"); return }
        #expect(store.failureReason != nil && store.orgs.isEmpty)
        source.set(me: .success(twoOrgs))
        await store.refresh()
        #expect(store.orgs.map(\.id) == ["acme", "lab"] && store.failureReason == nil)
        let read = store.orgsRead.whole
        source.set(me: .failure(NodeError.http(status: 503, message: "down")))
        await store.refresh()
        #expect(store.orgsRead.whole == read && store.failureReason != nil, "what was read stays, with the reason")
        source.set(me: .failure(CancellationError()))
        await store.refresh()
        #expect(store.orgsRead.whole == read, "a cancelled read says nothing")
        #expect(!store.isReading)
    }
}
