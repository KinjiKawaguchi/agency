@testable import AgencyAPI
import Foundation
import Testing

@Suite("Held root changes on the wire")
struct RootChangesWireTests {
    private func me(_ extra: String) throws -> Me {
        let json = #"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[]\#(extra)}"#
        return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
    }

    private let held = #"{"id":"c1","org":"acme","what":"add member carol (Carol)","receivedAt":"2026-11-26T09:00:00Z"}"#

    @Test("a node that names none, or says the list is empty, leaves the owner with none")
    func none() throws {
        #expect(try me("").rootChanges.isEmpty)
        #expect(try me(#","rootChanges":[]"#).rootChanges.isEmpty)
    }

    @Test("a held change reads with its id, org, words and time, and without the fields a node of today does not give")
    func reads() throws {
        let change = try #require(try me(#","rootChanges":[\#(held)]"#).rootChanges.first)
        #expect(change == RootChangeRef(id: "c1", org: "acme", what: "add member carol (Carol)", receivedAt: "2026-11-26T09:00:00Z"))
        #expect(change.kind == nil && change.member == nil && change.label == nil && change.device == nil)
    }

    @Test("the kind and the fields it is worded from are read when the node gives them, and an empty one is none")
    func fields() throws {
        let json = #"{"id":"c2","org":"acme","receivedAt":"2026-11-26T09:00:00Z","kind":"addDevice","member":"bob","label":"iPhone","device":""}"#
        let change = try #require(try me(#","rootChanges":[\#(json)]"#).rootChanges.first)
        #expect(change.kind == "addDevice" && change.member == "bob" && change.label == "iPhone")
        #expect(change.device == nil && change.what == nil)
    }

    @Test("a new KPI is read with its hidden characters shown, and one without a name is none while the change stays")
    func newKpi() throws {
        func read(_ newKpi: String) throws -> RootChangeRef {
            try #require(try me(#","rootChanges":[{"id":"c4","org":"acme","receivedAt":"2026-11-26T09:00:00Z","kind":"addKpi","newKpi":\#(newKpi)}]"#).rootChanges.first)
        }
        let given = try read(#"{"label":"Sign\u202Eups","unit":"money","currency":"USD","goodWhen":"higher"}"#)
        #expect(given.newKpi == HeldNewKpi(label: "Sign?ups", unit: "money", currency: "USD", goodWhen: "higher"))
        #expect(try read(#"{"label":"Sign-ups","unit":7,"currency":""}"#).newKpi == HeldNewKpi(label: "Sign-ups"))
        for other in ["null", "7", "{}", #"{"label":""}"#] { #expect(try read(other).newKpi == nil, Comment(rawValue: other)) }
    }

    @Test("an entry that is not a held change is left out, and the account still reads with the others")
    func lossy() throws {
        let entries = [#"{"id":"","org":"acme","what":"x","receivedAt":"t"}"#, #"{"org":"acme","what":"x","receivedAt":"t"}"#, #"7"#, #"{"id":"c3","org":"acme","receivedAt":""}"#, held]
        #expect(try me(#","rootChanges":[\#(entries.joined(separator: ","))]"#).rootChanges.map(\.id) == ["c1"])
    }

    @Test("a list that is not a list is none, and does not make the account unreadable")
    func notAList() throws {
        #expect(try me(#","rootChanges":"later""#).rootChanges.isEmpty)
        #expect(try me(#","rootChanges":{"id":"c1"}"#).rootChanges.isEmpty)
    }

    @Test("a device change's outcome reads for the ones this app knows, the held one, and one it does not know")
    func outcomes() throws {
        func result(_ json: String) throws -> DeviceChangeResult { try JSONDecoder().decode(DeviceChangeResult.self, from: Data(json.utf8)) }
        #expect(try result(#"{"outcome":"applied"}"#).outcome == .applied)
        #expect(try result(#"{"outcome":"delivered"}"#).outcome == .delivered)
        #expect(try result(#"{"outcome":"queued","message":"asleep"}"#) == DeviceChangeResult(outcome: .queued, message: "asleep"))
        #expect(try result(#"{"outcome":"pending","message":"Approved here"}"#) == DeviceChangeResult(outcome: .pending, message: "Approved here"))
        #expect(try result(#"{"outcome":"later","message":"m"}"#) == DeviceChangeResult(outcome: .unknown("later"), message: "m"))
    }
}

@Suite("A held change's other fields")
struct RootChangeOtherFieldsTests {
    private func change(_ fields: String) throws -> RootChangeRef {
        try JSONDecoder().decode(RootChangeRef.self, from: Data(#"{"id":"c","org":"acme","receivedAt":"2026-11-26T09:00:00Z"\#(fields)}"#.utf8))
    }

    @Test("the team, the project, the KPIs, the target, the custodies and the lines of an agent's change are read, and shown without what hides or reorders text")
    func read() throws {
        let read = try change(#","kind":"setAim","team":"app","epic":"P\u202E-12","kpi":"k","replaces":"j","unit":"web","value":"500","by":"2026-12-31","weeklyBudgetUsd":7,"custody":["hardware","browser"],"changes":["add member erin (Erin)","line\u202E two"]"#)
        #expect(read.team == "app" && read.epic == "P?-12" && read.kpi == "k" && read.replaces == "j" && read.unit == "web" && read.value == "500" && read.by == "2026-12-31")
        #expect(read.weeklyBudgetUsd == 7 && read.custody == ["hardware", "browser"] && read.changes == ["add member erin (Erin)", "line? two"])
    }

    @Test("a field in a form the app does not expect is left out, and does not take the change or the others away")
    func odd() throws {
        let read = try change(#","kind":"setTalkCustody","team":7,"custody":"hardware","changes":[1,"a"],"epic":"","by":null,"value":"5""#)
        #expect(read.kind == "setTalkCustody" && read.value == "5")
        #expect(read.team == nil && read.custody == nil && read.changes == nil && read.epic == nil && read.by == nil)
        #expect(try change(#","custody":[],"changes":[]"#).custody == nil)
        #expect(try change("").changes == nil)
    }
}
