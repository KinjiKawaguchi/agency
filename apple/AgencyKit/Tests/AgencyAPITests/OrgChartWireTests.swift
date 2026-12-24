import Foundation
import Testing
@testable import AgencyAPI

@Suite("The org chart answer")
struct OrgChartWireTests {
    private func decode(_ json: String) throws -> OrgChartAnswer {
        try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    @Test("the node's own sample is read as it is: units with their heads, teams, counts and waits, and members with who they report to")
    func sample() throws {
        let chart = try JSONDecoder().decode(OrgChartAnswer.self, from: Fixtures.sample("orgchart"))
        #expect(chart.org == "acme" && chart.label == "Acme" && chart.version == 14 && chart.head == "alice")
        #expect(chart.units.map(\.id) == ["product", "dev", "app", "app-ios", "web", "studio", "labs"])
        let dev = try #require(chart.units.first { $0.id == "dev" })
        #expect(dev.parent == "product" && dev.head == "dev-lead" && dev.team == nil)
        #expect(dev.holds == ChartHolds(people: 1, agents: 2) && dev.waiting == 7)
        let web = try #require(chart.units.first { $0.id == "web" })
        #expect(web.team == ChartTeam(node: "https://node.example.com"))
        #expect(web.runtimeLead == ChartRuntimeLead(name: "lead", party: "carol"))
        #expect(chart.members.map(\.id) == ["alice", "dev-lead", "app-lead", "carol", "bob", "erin"])
        let lead = try #require(chart.members.first { $0.id == "dev-lead" })
        #expect(lead.kind == .agent && lead.unit == "dev" && lead.reportsTo == "alice" && lead.heads == ["dev", "web"])
    }

    @Test("what the node leaves out is nil and never a number: a unit that waits on nothing it knows, a top unit, a member of no unit, the org's head")
    func leftOut() throws {
        let chart = try JSONDecoder().decode(OrgChartAnswer.self, from: Fixtures.sample("orgchart"))
        let studio = try #require(chart.units.first { $0.id == "studio" })
        #expect(studio.waiting == nil && studio.head == nil && studio.team == nil && studio.runtimeLead == nil)
        #expect(chart.units.first { $0.id == "product" }?.parent == nil)
        let erin = try #require(chart.members.first { $0.id == "erin" })
        #expect(erin.unit == nil && erin.reportsTo == "alice")
        #expect(chart.members.first { $0.id == "alice" }?.reportsTo == nil)
        #expect(try decode(#"{"org":"a","label":"A","version":1,"units":[],"members":[]}"#).head == nil)
    }

    @Test("the shape of the org is 2, 1 or missing as the node says it, and a form the app cannot read is no shape rather than a failure")
    func shape() throws {
        let head = #"{"org":"a","label":"A","version":1,"units":[],"members":[]"#
        #expect(try decode(head + #","shape":2}"#).isInUnits)
        #expect(try decode(head + #","shape":1}"#).shape?.number == 1)
        #expect(try !decode(head + #","shape":1}"#).isInUnits)
        #expect(try decode(head + "}").shape == nil)
        #expect(try !decode(head + "}").isInUnits)
        #expect(try !decode(head + #","shape":"two"}"#).isInUnits)
        #expect(try !decode(head + #","shape":null}"#).isInUnits)
        #expect(try JSONDecoder().decode(OrgChartAnswer.self, from: Fixtures.sample("orgchart")).isInUnits, "the node's sample is an org in units")
    }

    @Test("the seats are read in the node's order, one in a unit and one in none; an org with none says an empty list, and a node that leaves the field out says nothing, which is not none")
    func seats() throws {
        let sample = try JSONDecoder().decode(OrgChartAnswer.self, from: Fixtures.sample("orgchart"))
        #expect(sample.seats == [ChartSeat(id: "frank", label: "Frank", unit: "app"), ChartSeat(id: "grace", label: "Grace")])
        let head = #"{"org":"a","label":"A","version":1,"units":[],"members":[]"#
        #expect(try decode(head + #","seats":[]}"#).seats == [])
        #expect(try decode(head + "}").seats == nil)
    }

    @Test("a member's kind the app does not know is read as unknown, and never as a person or an agent")
    func unknownKind() throws {
        let chart = try decode(#"{"org":"a","label":"A","version":1,"units":[],"members":[{"id":"x","label":"X","kind":"robot","heads":[]}]}"#)
        #expect(chart.members[0].kind == .unknown)
    }

    @Test("`heads` is required: an answer without it is not read as heading nothing")
    func headsRequired() {
        #expect(throws: DecodingError.self) {
            try decode(#"{"org":"a","label":"A","version":1,"units":[],"members":[{"id":"x","label":"X","kind":"person"}]}"#)
        }
    }

    @Test("the capability orgChart is named, and a node that does not list it does not have it")
    func capability() {
        #expect(About(capabilities: ["orgChart"]).has(.orgChart))
        #expect(!About(capabilities: ["budget"]).has(.orgChart))
    }

    @Test("the names the node gives are shown without the characters that reorder them: the org, a unit, a member, the runtime's lead and a seat")
    func shownNames() throws {
        let bad = "Eve\u{202E}cba"
        let json = #"{"org":"a","label":"\#(bad)","version":1,"units":[{"id":"u","label":"\#(bad)","holds":{"people":0,"agents":0},"runtimeLead":{"name":"\#(bad)"}}],"members":[{"id":"m","label":"\#(bad)","kind":"person","heads":[]}],"seats":[{"id":"s","label":"\#(bad)"}]}"#
        let chart = try decode(json)
        let shown = "Eve?cba"
        #expect(chart.label == shown && chart.units[0].label == shown && chart.members[0].label == shown && chart.units[0].runtimeLead?.name == shown)
        #expect(chart.seats?.first?.label == shown)
    }

    @Test("the client asks the chart of the org, with the org's id quoted into the path")
    func route() async throws {
        let sample = String(decoding: try Fixtures.sample("orgchart"), as: UTF8.self)
        let transport = ScriptedTransport([("GET /api/orgs/acme/chart", json(sample))])
        let chart = try await NodeClient(transport: transport, accessToken: { "access-jwt" }).orgChart(org: "acme")
        #expect(chart.units.count == 7 && transport.requests.map(\.path) == ["/api/orgs/acme/chart"])
    }
}
