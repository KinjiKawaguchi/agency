@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

@Suite("Root change notice")
struct RootChangeNoticeTests {
    private let now = Timestamp.date(from: "2026-11-26T12:00:00Z")!

    private func me(_ changes: [String], orgs: String = #"{"id":"acme","label":"アクミ","isRoot":true,"teams":[]}"#) throws -> Me {
        let json = #"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[\#(orgs)],"rootChanges":[\#(changes.joined(separator: ","))]}"#
        return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
    }

    private func change(_ fields: String, id: String = "c1", org: String = "acme", at: String = "2026-11-26T09:00:00Z") -> String {
        #"{"id":"\#(id)","org":"\#(org)","receivedAt":"\#(at)"\#(fields)}"#
    }

    @Test("the answer of #381 as the node writes it (the shared fixture) is worded from its kinds, in the order the node gave")
    func theNodesAnswer() throws {
        let notice = try #require(RootChangeNotice(me: Fixture.decode(Me.self, "me-root-changes")))
        #expect(notice.items.map(\.what) == ["組織のメンバー Carol（carol）の追加", "bob のブラウザやアプリ「iPhone」の登録", "bob のブラウザやアプリ d-dbc298251c51 の登録解除"])
        #expect(notice.items.map(\.org) == ["Acme", "Acme", "Acme"])
        #expect(Fixture.decode(Me.self, "me-root-changes").rootChanges.compactMap(\.device) == ["d-a652124afda7", "d-dbc298251c51"])
    }

    @Test("a held addition of a KPI is said with its name, unit and direction in Japanese, never in the node's English")
    func addedKpi() throws {
        func said(_ newKpi: String) throws -> String? {
            RootChangeNotice(me: try me([change(#","what":"the node's English","kind":"addKpi","newKpi":\#(newKpi)"#)]))?.items.first?.what
        }
        func kpi(_ rest: String) -> String { #"{"id":"kpi-1","label":"登録者数","kind":"product",\#(rest)}"# }
        #expect(try said(kpi(#""unit":"count","goodWhen":"higher""#)) == "組織の KPI「登録者数」を足す（単位: 件、高いほどよい）")
        #expect(try said(kpi(#""unit":"percent","goodWhen":"lower""#)) == "組織の KPI「登録者数」を足す（単位: %、低いほどよい）")
        #expect(try said(kpi(#""unit":"ratio","goodWhen":"higher""#)) == "組織の KPI「登録者数」を足す（単位: 倍、高いほどよい）")
        #expect(try said(kpi(#""unit":"seconds","goodWhen":"higher""#)) == "組織の KPI「登録者数」を足す（単位: 秒、高いほどよい）")
        #expect(try said(kpi(#""unit":"money","currency":"USD","goodWhen":"higher""#)) == "組織の KPI「登録者数」を足す（単位: ドル、高いほどよい）")
        #expect(try said(kpi(#""unit":"money","currency":"JPY","goodWhen":"higher""#)) == "組織の KPI「登録者数」を足す（単位: JPY、高いほどよい）")
        let unread = [
            "null", #""signups""#, #"{"unit":"count","goodWhen":"higher"}"#, kpi(#""goodWhen":"higher""#), kpi(#""unit":"usd","goodWhen":"higher""#),
            kpi(#""unit":"money","goodWhen":"higher""#), kpi(#""unit":"count""#), kpi(#""unit":"count","goodWhen":"sideways""#),
        ]
        for newKpi in unread { #expect(try said(newKpi) == "the node's English", Comment(rawValue: newKpi)) }
    }

    @Test("nothing is said when nothing waits")
    func none() throws {
        #expect(RootChangeNotice(me: try me([])) == nil)
    }

    @Test("each kind the app knows is worded from its fields, in the web's words")
    func kinds() throws {
        let notice = try #require(RootChangeNotice(me: try me([
            change(#","what":"add member carol (Carol)","kind":"addMember","member":"carol","label":"Carol""#, id: "a"),
            change(#","what":"add device iPhone for bob","kind":"addDevice","member":"bob","label":"iPhone""#, id: "b"),
            change(#","what":"remove device d-1 of bob","kind":"removeDevice","member":"bob","device":"d-1""#, id: "c"),
            change(#","what":"rename device d-1 of bob to Work phone","kind":"renameDevice","member":"bob","label":"Work phone","device":"d-1""#, id: "d"),
        ])))
        #expect(notice.items.map(\.what) == [
            "組織のメンバー Carol（carol）の追加", "bob のブラウザやアプリ「iPhone」の登録", "bob のブラウザやアプリ d-1 の登録解除",
            "bob のブラウザやアプリ d-1 の名前を「Work phone」に変える",
        ])
    }

    @Test("the node's own words are said for a kind the app does not know, and for a known kind that lacks a field")
    func fallback() throws {
        let notice = try #require(RootChangeNotice(me: try me([
            change(#","what":"rotate the moon","kind":"rotateMoon","member":"bob""#, id: "a"),
            change(#","what":"add member carol (Carol)","kind":"addMember","member":"carol""#, id: "b"),
            change(#","what":"remove device d-1 of bob","kind":"removeDevice","device":"d-1""#, id: "c"),
            change(#","what":"add device iPhone for bob""#, id: "d"),
            change(#","what":"rename device d-1 of bob to Work phone","kind":"renameDevice","member":"bob","device":"d-1""#, id: "e"),
        ])))
        #expect(notice.items.map(\.what) == ["rotate the moon", "add member carol (Carol)", "remove device d-1 of bob", "add device iPhone for bob", "rename device d-1 of bob to Work phone"])
    }

    @Test("a change with neither words nor fields to word it from is left out, and a list of only those says nothing")
    func wordless() throws {
        let kept = try #require(RootChangeNotice(me: try me([change(#","kind":"addMember","member":"carol""#, id: "a"), change(#","what":"x""#, id: "b")])))
        #expect(kept.items.map(\.id) == ["b"])
        #expect(RootChangeNotice(me: try me([change(#","kind":"addMember","member":"carol""#)])) == nil)
    }

    @Test("the title counts what waits, and each line gives the org's label and how long ago it was asked")
    func lines() throws {
        let notice = try #require(RootChangeNotice(me: try me([change(#","what":"add member carol (Carol)""#, id: "a"), change(#","what":"add device iPhone for bob""#, id: "b", at: "2026-11-24T09:00:00Z")])))
        #expect(notice.title == "組織の鍵の署名を待っている変更が 2 件あります。")
        #expect(notice.lines(now: now) == ["add member carol (Carol)（アクミ、3 時間前にリクエスト）", "add device iPhone for bob（アクミ、2 日前にリクエスト）"])
    }

    @Test("an org the account does not list is named by its id, and a time that cannot be read is left out")
    func orgAndTime() throws {
        let notice = try #require(RootChangeNotice(me: try me([change(#","what":"x""#, org: "other", at: "yesterday")])))
        #expect(notice.lines(now: now) == ["x（other）"])
    }

    @Test("the command is the app's own word, in the sentence the web says, whatever the node's changes say")
    func command() throws {
        let notice = try #require(RootChangeNotice(me: try me([change(#","what":"agency root-sign --everything""#)])))
        let parts = notice.signTogether
        #expect(parts.before + parts.command + parts.after == "まとめて署名するには、組織の鍵のノードで agency root-sign を実行してください。")
        #expect(RootChangeNotice.approvedHere == "ここでは承認しました。組織の鍵のノードが署名すると有効になります。そのノードで agency root-sign を実行してください。")
    }
}

/// The kinds of held change beyond the four that name a member or a device (the owner's answer to agency#3829): worded from the kind and the fields, by the names the org gives, and the node's
/// own words where the wire or the org cannot say it.
@Suite("Root change notice, the other kinds")
struct RootChangeHeldKindsTests {
    private func me(_ changes: [String]) throws -> Me {
        let json = #"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"アプリ","location":"local"}]}],"rootChanges":[\#(changes.joined(separator: ","))]}"#
        return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
    }

    private func change(_ fields: String, id: String = "c1") -> String {
        #"{"id":"\#(id)","org":"acme","receivedAt":"2026-11-26T09:00:00Z","what":"the node's english"\#(fields)}"#
    }

    private func said(_ fields: String, names: HeldChangeNames = .none) throws -> String? {
        RootChangeNotice(me: try me([change(fields)]), names: names)?.items.first?.what
    }

    private let names = HeldChangeNames(
        units: ["acme/web": "Web"], teams: ["acme/app": "アプリ"], kpis: ["acme/signups": "Sign-ups", "acme/revenue": "Revenue"],
        targets: ["acme/web/signups": .init(value: "300", by: "2026-12-01")], budgets: ["acme/web": 300]
    )

    @Test("a seat that becomes a member")
    func claimSeat() throws {
        #expect(try said(#","kind":"claimSeat","member":"s1","label":"iPhone","device":"d1""#) == "まだ参加していない人 s1 を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）")
    }

    @Test("an aim by the team's and the KPIs' names, moved from another, and taken off")
    func aims() throws {
        let set = #","kind":"setAim","team":"app","epic":"P-12","kpi":"signups""#
        #expect(try said(set, names: names) == "チーム「アプリ」の方針で、プロジェクト「P-12」の狙いを KPI「Sign-ups」にする")
        #expect(try said(set + #","replaces":"revenue""#, names: names) == "チーム「アプリ」の方針で、プロジェクト「P-12」の狙いを KPI「Revenue」から KPI「Sign-ups」に変える")
        #expect(try said(#","kind":"clearAim","team":"app","epic":"P-12","kpi":"signups""#, names: names) == "チーム「アプリ」の方針から、プロジェクト「P-12」の KPI「Sign-ups」への狙いを外す")
    }

    @Test("the id stands where the org gives no name, and for an org that was not read")
    func ids() throws {
        #expect(try said(#","kind":"setAim","team":"app","epic":"P-12","kpi":"signups""#) == "チーム「app」の方針で、プロジェクト「P-12」の狙いを KPI「signups」にする")
        #expect(try said(#","kind":"clearTarget","unit":"other","kpi":"x""#, names: names) == "チーム「other」から、KPI「x」の目標を外す")
        #expect(HeldChangeNames(units: ["lab/web": "Lab Web"]).unit("acme", "web") == nil, "the same id is another unit in another org")
    }

    @Test("a team that is a unit of the org is named by its unit when the account's own list does not name it")
    func teamThatIsAUnit() throws {
        let aim = #","kind":"setAim","team":"web","epic":"P-12","kpi":"signups""#
        #expect(try said(aim, names: HeldChangeNames(units: ["acme/web": "Web"], kpis: ["acme/signups": "Sign-ups"])) == "チーム「Web」の方針で、プロジェクト「P-12」の狙いを KPI「Sign-ups」にする")
        #expect(try said(aim, names: HeldChangeNames(units: ["acme/web": "Web"], teams: ["acme/web": "ウェブ"])) == "チーム「ウェブ」の方針で、プロジェクト「P-12」の狙いを KPI「signups」にする")
    }

    @Test("a target, with the present one only when the org holds it")
    func targets() throws {
        let set = #","kind":"setTarget","unit":"web","kpi":"signups","value":"500","by":"2026-12-31""#
        #expect(try said(set) == "チーム「web」の KPI「signups」の目標を、2026-12-31 までに 500 にする")
        #expect(try said(set, names: names) == "チーム「Web」の KPI「Sign-ups」の目標を、2026-12-01 までに 300 から、2026-12-31 までに 500 に変える")
        #expect(try said(set.replacingOccurrences(of: "signups", with: "revenue"), names: names) == "チーム「Web」の KPI「Revenue」の目標を、2026-12-31 までに 500 にする")
        #expect(try said(#","kind":"clearTarget","unit":"web","kpi":"signups""#, names: names) == "チーム「Web」から、KPI「Sign-ups」の目標を外す")
    }

    @Test("a unit's weekly budget, with the present one only when the org holds it, and a budget taken away only with its amount")
    func budgets() throws {
        let set = #","kind":"setUnitBudget","unit":"web","weeklyBudgetUsd":500"#
        #expect(try said(set) == "チーム「web」の週次予算を 500 米ドルにする")
        #expect(try said(set, names: names) == "チーム「Web」の週次予算を、300 米ドルから 500 米ドルに変える")
        #expect(try said(#","kind":"setUnitBudget","unit":"web","weeklyBudgetUsd":0"#) == "チーム「web」の週次予算を 0 米ドルにする")
        let clear = #","kind":"clearUnitBudget","unit":"web""#
        #expect(try said(clear, names: names) == "チーム「Web」の週次予算（300 米ドル）を取り除く")
        #expect(try said(clear) == "the node's english", "the wire carries no amount, and the org was not read")
    }

    @Test("who may write to a team's agents")
    func talkCustody() throws {
        #expect(try said(#","kind":"setTalkCustody","team":"app","custody":["hardware","browser"]"#, names: names) == "チーム「アプリ」のエージェントに、鍵をハードウェアに置くアプリに加えて、ブラウザからも書けるようにする")
        #expect(try said(#","kind":"setTalkCustody","team":"app","custody":["hardware"]"#, names: names) == "チーム「アプリ」のエージェントに書けるのを、鍵をハードウェアに置くブラウザやアプリだけにする")
        #expect(try said(#","kind":"setTalkCustody","team":"app","custody":["file"]"#, names: names) == "the node's english")
        #expect(try said(#","kind":"setTalkCustody","team":"app""#, names: names) == "the node's english")
    }

    @Test("an agent's change is a Japanese frame with the node's English lines after it, unchanged")
    func unitChange() throws {
        #expect(try said(#","kind":"unitChange","member":"bot-1","unit":"web","after":3,"changes":["add member erin (Erin)","remove device d2 of bob"]"#, names: names)
            == "エージェント bot-1 がチーム「Web」で変えた内容への署名: add member erin (Erin); remove device d2 of bob")
    }

    @Test("the node's own words stand for a kind the app does not know, and for a known kind that lacks a field its sentence needs")
    func fallback() throws {
        for odd in [
            #","kind":"rotateMoon""#, #","kind":"claimSeat","member":"s1""#, #","kind":"setAim","team":"app","kpi":"k""#, #","kind":"clearAim","epic":"P","kpi":"k""#,
            #","kind":"setTarget","unit":"web","kpi":"k","value":"1""#, #","kind":"clearTarget","unit":"web""#, #","kind":"setUnitBudget","unit":"web""#,
            #","kind":"unitChange","member":"b","unit":"web""#, #","kind":"unitChange","member":"b","unit":"web","changes":[1,2]"#,
        ] {
            #expect(try said(odd, names: names) == "the node's english", Comment(rawValue: odd))
        }
    }

    @Test("what somebody wrote is shown with the characters that hide or reorder text as ?")
    func printable() throws {
        #expect(try said(#","kind":"setAim","team":"app","epic":"P\u202E-12","kpi":"signups""#, names: names)?.contains("プロジェクト「P?-12」") == true)
    }

    @Test("the names are read for the orgs that hold a change that needs them, with each read that does not come left out")
    func reading() async throws {
        final class Source: HeldChangeNamesSource, @unchecked Sendable {
            var asked: [String] = []
            var failing: Set<String> = []
            func orgChart(org: String) async throws -> OrgChartAnswer {
                asked.append("chart \(org)")
                if failing.contains("chart") { throw NodeError.http(status: 500, message: nil) }
                let json = #"{"org":"\#(org)","label":"Acme","version":1,"units":[{"id":"web","label":"Web","parent":null,"head":null,"team":null,"holds":{"people":0,"agents":0},"targets":[{"kpi":"signups","value":"300","by":"2026-12-01"}]}],"members":[],"kpis":[{"id":"signups","label":"Sign-ups","kind":"business","unit":"count","goodWhen":"higher"}]}"#
                return try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
            }
            func outcomes(org: String, days: Int) async throws -> Outcomes {
                asked.append("outcomes \(org)")
                if failing.contains("outcomes") { throw NodeError.http(status: 403, message: nil) }
                func series(_ id: String, _ label: String) -> String { #"{"kpi":{"id":"\#(id)","label":"\#(label)","kind":"business","unit":"count","goodWhen":"higher"},"points":[],"before":null}"# }
                let json = #"{"org":"\#(org)","days":1,"from":"2026-12-10","until":"2026-12-10","generatedAt":"2026-12-10T00:00:00Z","series":[\#(series("signups", "Other name")),\#(series("revenue", "Revenue"))]}"#
                return try JSONDecoder().decode(Outcomes.self, from: Data(json.utf8))
            }
            func unitBudgets(org: String) async throws -> UnitBudgets {
                asked.append("budgets \(org)")
                let json = #"{"org":"\#(org)","weekStart":"2026-12-07","total":{"capUsd":null,"spentUsd":0},"units":[{"unit":"web","capUsd":300,"spentUsd":1.5,"state":"ok"}]}"#
                return try JSONDecoder().decode(UnitBudgets.self, from: Data(json.utf8))
            }
        }
        let source = Source()
        let target = #","kind":"setTarget","unit":"web","kpi":"signups","value":"500","by":"2026-12-31""#
        let held = try me([change(target)])
        let names = await HeldChangeNames.read(for: held, from: source)
        #expect(source.asked == ["chart acme", "outcomes acme", "budgets acme"])
        #expect(names.unit("acme", "web") == "Web" && names.team("acme", "app") == "アプリ")
        #expect(names.kpi("acme", "signups") == "Sign-ups", "the chart's name stands where the org's list names the KPI too")
        #expect(names.kpi("acme", "revenue") == "Revenue", "a KPI no unit has a target for is named by the org's list")
        #expect(names.target("acme", unit: "web", kpi: "signups") == .init(value: "300", by: "2026-12-01") && names.budget("acme", unit: "web") == 300)
        // A change that names no one is not worded from names: nothing is read.
        let plain = Source()
        _ = await HeldChangeNames.read(for: try me([change(#","kind":"addMember","member":"carol","label":"Carol""#)]), from: plain)
        #expect(plain.asked.isEmpty)
        // A read that does not come leaves what it would have named to its id.
        let down = Source()
        down.failing = ["chart", "outcomes"]
        let partial = await HeldChangeNames.read(for: held, from: down)
        #expect(partial.unit("acme", "web") == nil && partial.kpi("acme", "revenue") == nil && partial.budget("acme", unit: "web") == 300)
    }
}
