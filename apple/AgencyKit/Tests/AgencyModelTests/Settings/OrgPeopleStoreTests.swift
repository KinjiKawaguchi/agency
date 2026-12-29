import Foundation
import Testing

@testable import AgencyAPI
@testable import AgencyModel

private final class ScriptedPeople: OrgPeopleSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _people: [String: Result<OrgPeopleAnswer, Error>] = [:]
    private var _charts: [String: Result<OrgChartAnswer, Error>] = [:]
    private var _asked: [String] = []
    var asked: [String] { lock.withLock { _asked } }
    func set(_ org: String, people: Result<OrgPeopleAnswer, Error>, chart: Result<OrgChartAnswer, Error>? = nil) {
        lock.withLock { _people[org] = people; _charts[org] = chart ?? .failure(NodeError.http(status: 404, message: nil)) }
    }
    func me() async throws -> Me { throw NodeError.http(status: 500, message: nil) }
    func orgPeople(org: String) async throws -> OrgPeopleAnswer {
        try lock.withLock { _asked.append(org); return try (_people[org] ?? .failure(NodeError.http(status: 500, message: nil))).get() }
    }
    func orgChart(org: String) async throws -> OrgChartAnswer {
        try lock.withLock { try (_charts[org] ?? .failure(NodeError.http(status: 404, message: nil))).get() }
    }
}

@MainActor
@Suite("The people of the orgs the viewer holds the root of")
struct OrgPeopleStoreTests {
    private func ref(_ id: String, isRoot: Bool = true) throws -> OrgRef {
        try JSONDecoder().decode(OrgRef.self, from: Data(#"{"id":"\#(id)","label":"Org \#(id)","isRoot":\#(isRoot),"teams":[]}"#.utf8))
    }

    private func people(_ org: String, labels: [String], nodes: [String] = []) throws -> OrgPeopleAnswer {
        let members = labels.enumerated().map { #"{"id":"p\#($0.offset)","label":"\#($0.element)","role":"member","isHosted":false,"devices":[]}"# }.joined(separator: ",")
        let hosting = nodes.map { #"{"id":"\#($0)","label":"\#($0)","account":"a-\#($0)"}"# }.joined(separator: ",")
        let json = #"{"org":"\#(org)","members":[\#(members)],"nodes":[\#(hosting)],"seats":[],"externals":[]}"#
        return try JSONDecoder().decode(OrgPeopleAnswer.self, from: Data(json.utf8))
    }

    private func chart(agents: Int, inUnits: Bool = true, viewer: String? = nil) -> OrgChartAnswer {
        let members = (0..<agents).map { ChartMember(id: "a\($0)", label: "Agent \($0)", kind: .agent) } + [ChartMember(id: "p0", label: "Alice", kind: .person)]
        return OrgChartAnswer(org: "acme", label: "Acme", version: 1, viewer: viewer, units: [], members: members, shape: inUnits ? 2 : 1)
    }

    @Test("nothing is offered before the node has answered, and the row is offered once an org of the viewer's gives its people")
    func offered() async throws {
        let source = ScriptedPeople()
        source.set("acme", people: .success(try people("acme", labels: ["Alice", "Bob"])), chart: .success(chart(agents: 9, viewer: "p0")))
        let store = OrgPeopleStore(source: source)
        #expect(!store.isOffered && store.readings.isEmpty)
        await store.refresh(orgs: [try ref("acme")])
        #expect(store.isOffered)
        let whole = try #require(store.readings.first?.whole)
        #expect(whole.people.map(\.label) == ["Alice", "Bob"] && whole.agentCount == 9 && whole.viewerId == "p0" && whole.orgLabel == "Org acme")
    }

    @Test("an org whose root this node does not hold is not asked about, and one the node refuses or does not serve is left out with no word")
    func notTheViewers() async throws {
        let source = ScriptedPeople()
        source.set("mine", people: .success(try people("mine", labels: ["Alice"])))
        source.set("refused", people: .failure(NodeError.http(status: 403, message: nil)))
        source.set("absent", people: .failure(NodeError.http(status: 404, message: nil)))
        let store = OrgPeopleStore(source: source)
        await store.refresh(orgs: [try ref("other", isRoot: false), try ref("refused"), try ref("absent"), try ref("mine")])
        #expect(source.asked == ["refused", "absent", "mine"], "an org the viewer does not hold the root of is not asked")
        #expect(store.readings.count == 1 && store.readings.first?.whole?.org == "mine")
        let refusing = ScriptedPeople()
        refusing.set("refused", people: .failure(NodeError.http(status: 403, message: nil)))
        let none = OrgPeopleStore(source: refusing)
        await none.refresh(orgs: [try ref("refused")])
        #expect(!none.isOffered)
    }

    @Test("this node is said to hold the offered orgs, by name and in the node's order, one whose read failed among them, and no other")
    func heldOrgs() async throws {
        let source = ScriptedPeople()
        source.set("a", people: .success(try people("a", labels: ["X"])))
        source.set("down", people: .failure(NodeError.http(status: 503, message: nil)))
        source.set("refused", people: .failure(NodeError.http(status: 403, message: nil)))
        let store = OrgPeopleStore(source: source)
        #expect(store.heldOrgs.isEmpty)
        await store.refresh(orgs: [try ref("down"), try ref("other", isRoot: false), try ref("refused"), try ref("a")])
        #expect(store.heldOrgs == ["Org down", "Org a"])
        #expect(Ja.Settings.Members.heldOrgs(["Acme", "Lab"]) == "Acme と Lab")
        #expect(Ja.Settings.Members.heldOrgs(["a"]) == "a" && Ja.Settings.Members.heldOrgs(["a", "b", "c"]) == "a、b、c")
    }

    @Test("the agents are counted only from a chart written in units, and are not known, which is not 0, when the chart cannot be read")
    func agents() async throws {
        let source = ScriptedPeople()
        source.set("units", people: .success(try people("units", labels: ["A"])), chart: .success(chart(agents: 3)))
        source.set("departments", people: .success(try people("departments", labels: ["A"])), chart: .success(chart(agents: 3, inUnits: false)))
        source.set("nochart", people: .success(try people("nochart", labels: ["A"])))
        let store = OrgPeopleStore(source: source)
        await store.refresh(orgs: [try ref("units"), try ref("departments"), try ref("nochart")])
        #expect(store.readings.map { $0.whole?.agentCount } == [3, nil, nil])
    }

    @Test("a failed read is unreadable, and a later failed read keeps what was shown")
    func failures() async throws {
        let source = ScriptedPeople()
        source.set("acme", people: .failure(NodeError.http(status: 503, message: nil)))
        let store = OrgPeopleStore(source: source)
        await store.refresh(orgs: [try ref("acme")])
        #expect(store.isOffered && store.readings == [.unreadable(failures: [ReadFailure(why: OrgPeopleStore.noReason)])])
        source.set("acme", people: .success(try people("acme", labels: ["Alice"])))
        await store.refresh(orgs: [try ref("acme")])
        #expect(store.readings.first?.whole?.people.count == 1)
        source.set("acme", people: .failure(NodeError.http(status: 503, message: nil)))
        await store.refresh(orgs: [try ref("acme")])
        #expect(store.readings.first?.whole?.people.count == 1, "what is on screen stays")
    }

    @Test("the row says the people and the agents of the orgs, only when every org says its own, and nothing while it has not been read")
    func rowValue() async throws {
        #expect(SettingsPeople(nil) == .unread)
        let source = ScriptedPeople()
        source.set("a", people: .success(try people("a", labels: ["X", "Y"])), chart: .success(chart(agents: 4)))
        source.set("b", people: .success(try people("b", labels: ["Z"])), chart: .success(chart(agents: 5)))
        let store = OrgPeopleStore(source: source)
        #expect(SettingsPeople(store) == .unread)
        await store.refresh(orgs: [try ref("a"), try ref("b")])
        #expect(SettingsPeople(store) == .counts(people: 3, agents: 9) && SettingsPeople(store).text == "人 3、エージェント 9")
        source.set("b", people: .success(try people("b", labels: ["Z"])))
        await store.refresh(orgs: [try ref("a"), try ref("b")])
        #expect(SettingsPeople(store) == .counts(people: 3, agents: nil) && SettingsPeople(store).text == "人 3")
        let failing = ScriptedPeople()
        failing.set("a", people: .failure(NodeError.http(status: 503, message: nil)))
        let broken = OrgPeopleStore(source: failing)
        await broken.refresh(orgs: [try ref("a")])
        #expect(SettingsPeople(broken) == .unreadable && SettingsPeople(broken).text == "読み込めません")
    }
}
