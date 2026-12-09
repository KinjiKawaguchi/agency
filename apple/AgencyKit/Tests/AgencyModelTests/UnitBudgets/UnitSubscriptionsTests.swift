@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

@Suite("The subscriptions on a unit's budget tab")
struct UnitSubscriptionsTests {
    private let now = Date(timeIntervalSince1970: 1_795_521_600)

    /// `top` runs on the home node; `app`, below it, on `b`; `ops` on `c`; `lab` is a top unit on `d`.
    private let tree = UnitTree(units: [
        ChartUnit(id: "top", label: "Top", team: ChartTeam(node: "https://home.example"), holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "app", label: "App", parent: "top", team: ChartTeam(node: "HTTPS://B.example:443"), holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "ops", label: "Ops", parent: "top", team: ChartTeam(node: "https://c.example"), holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "lab", label: "Lab", team: ChartTeam(node: "https://d.example"), holds: ChartHolds(people: 0, agents: 0)),
    ])

    /// A window as the node answers it; `forecast` is the member the node gave (none: an earlier release, which leaves it out).
    private func window(_ used: Int, resetsInHours: Double, length: Int = 168, name: String = "sevenDay", forecast: String? = nil) -> String {
        let member = forecast.map { #","forecast":\#($0)"# } ?? ""
        return #"{"name":"\#(name)","lengthHours":\#(length),"utilization":\#(used),"resetsAt":"\#(Timestamp.string(from: now.addingTimeInterval(resetsInHours * 3600)))"\#(member)}"#
    }

    private func source(_ id: String, kind: String = "subscription", windows: [String] = [], same: String = "[]") -> String {
        #"{"id":"\#(id)","label":"\#(id.uppercased())","kind":"\#(kind)","windows":[\#(windows.joined(separator: ","))],"sameAs":\#(same)}"#
    }

    private func node(_ origin: String, home: Bool = false, _ state: String) -> String {
        #"{"node":{"origin":"\#(origin)","label":"label of \#(origin)"},"isHome":\#(home),\#(state)}"#
    }

    private func read(_ sources: [String]) -> String { #""state":"read","sources":[\#(sources.joined(separator: ","))]"# }

    private func funding(_ nodes: [String], thresholds: String = "[]") throws -> OrgFunding {
        try JSONDecoder().decode(OrgFunding.self, from: Data(#"{"funding":{"nodes":[\#(nodes.joined(separator: ","))]},"thresholds":\#(thresholds)}"#.utf8))
    }

    private func nodes(of unit: String = "top", _ answer: OrgFunding) -> [SubscriptionNode] {
        UnitSubscriptions.nodes(of: unit, in: tree, funding: answer, now: now)
    }

    private func card(_ answer: OrgFunding, unit: String = "top", node index: Int = 0) throws -> SubscriptionCard {
        guard case .cards(let cards) = nodes(of: unit, answer)[index].body else { throw Skipped() }
        return cards[0]
    }

    private struct Skipped: Error {}

    @Test("only the nodes the unit's teams run on are told, in the node's order, an origin written another way being the same node")
    func nodesOfTheUnit() throws {
        let answer = try funding([
            node("https://home.example", home: true, read([])), node("https://b.example", read([])), node("https://c.example", read([])), node("https://d.example", read([])),
        ])
        #expect(nodes(answer).map(\.origin) == ["https://home.example", "https://b.example", "https://c.example"])
        #expect(nodes(of: "lab", answer).map(\.origin) == ["https://d.example"])
        #expect(nodes(of: "app", answer).map(\.origin) == ["https://b.example"])
        #expect(UnitSubscriptions.origin(of: "https://B.example:443") == "https://b.example" && UnitSubscriptions.origin(of: "http://b.example:8080") == "http://b.example:8080")
        #expect(UnitSubscriptions.origin(of: "not an address") == "not an address")
    }

    @Test("the node's origin is read as the team's is: a spelling that differs only in case or a default port is the same node")
    func originSpelling() throws {
        let answer = try funding([node("https://home.example", home: true, read([])), node("HTTPS://B.example:443", read([]))])
        #expect(nodes(answer).map(\.label) == ["label of https://home.example", "label of HTTPS://B.example:443"])
    }

    @Test("a window that resets this very moment is already from before the reset; one more than a moment later is not")
    func resetBoundary() throws {
        func window(resetsInHours hours: Double) throws -> SubscriptionCard.Window? {
            try card(funding([node("https://home.example", home: true, read([source("s", windows: [self.window(40, resetsInHours: hours)])]))])).window
        }
        #expect(try window(resetsInHours: 0)?.isStale == true)
        #expect(try window(resetsInHours: 0.01)?.isStale == false)
    }

    @Test("a window used exactly to the line to watch is not past it")
    func atTheLine() throws {
        let answer = try funding(
            [node("https://home.example", home: true, read([source("s", windows: [window(50, resetsInHours: 84, forecast: #"{"projectedAtReset":100,"hasPace":true,"status":"onPace"}"#)])]))], thresholds: #"[{"source":"s","sevenDayThreshold":50}]"#
        )
        #expect(try card(answer).window?.pace == .expected(percent: 100))
    }

    @Test("each state of a node says its own line and body: read, unreachable, not shown, not offered; the home node is the home node whatever it says")
    func states() throws {
        let answer = try funding([
            node("https://home.example", home: true, #""state":"unreachable","reason":"no answer""#),
            node("https://b.example", read([source("pro", windows: [window(30, resetsInHours: 100)])])),
            node("https://c.example", #""state":"notShown""#),
            node("https://d.example", #""state":"notOffered","release":"0.7.0""#),
        ])
        let all = UnitSubscriptions.nodes(of: "top", in: UnitTree(units: tree.units.values.map { unit in
            ChartUnit(id: unit.id, label: unit.label, parent: unit.parent, team: unit.id == "ops" ? ChartTeam(node: "https://d.example") : unit.team, holds: unit.holds)
        } + [ChartUnit(id: "x", label: "X", parent: "top", team: ChartTeam(node: "https://c.example"), holds: ChartHolds(people: 0, agents: 0))]), funding: answer, now: now)
        #expect(all.map(\.status) == [.home, .readableLess, .notShared, .notSupported])
        #expect(all[0].body == .unreachable && all[2].body == .notShown && all[3].body == .cannotShare(release: "0.7.0"))
        guard case .cards(let cards) = all[1].body else { Issue.record("not cards"); return }
        #expect(cards.map(\.id) == ["pro"] && cards[0].isOtherNode)
        let unreachable = try funding([node("https://home.example", home: true, read([])), node("https://b.example", #""state":"unreachable","reason":"no answer""#)])
        #expect(nodes(unreachable)[1].status == .unreadable && nodes(unreachable)[1].body == .unreachable)
    }

    @Test("a node with no subscription says so; a source that is not a subscription is not drawn")
    func noSubscriptions() throws {
        let answer = try funding([node("https://home.example", home: true, read([source("key", kind: "apiKey")]))])
        #expect(nodes(answer)[0].body == .noSubscriptions)
        let none = try funding([node("https://home.example", home: true, read([]))])
        #expect(nodes(none)[0].body == .noSubscriptions)
    }

    @Test("the line to watch is the home node's alone: a source of another node with the same id has none")
    func thresholdIsHomes() throws {
        let answer = try funding(
            [node("https://home.example", home: true, read([source("max", windows: [window(50, resetsInHours: 100)])])), node("https://b.example", read([source("max", windows: [window(50, resetsInHours: 100)])]))],
            thresholds: #"[{"source":"max","sevenDayThreshold":80}]"#
        )
        #expect(try card(answer).window?.threshold == 80)
        #expect(try card(answer, node: 1).window?.threshold == nil)
    }

    @Test("only the weekly window is drawn; a source with none says its usage could not be read, which is not a window of 0")
    func weeklyWindow() throws {
        let answer = try funding([node("https://home.example", home: true, read([
            source("a", windows: [window(10, resetsInHours: 3, length: 5, name: "fiveHour"), window(62, resetsInHours: 100)]), source("b", windows: [window(10, resetsInHours: 3, length: 5, name: "fiveHour")]),
        ]))])
        guard case .cards(let cards) = nodes(answer)[0].body else { Issue.record("not cards"); return }
        #expect(cards[0].window?.used == 62 && cards[1].window == nil)
    }

    @Test("the pace says one fact: past the line, when it is reached, when the limit is, what the reset brings, no pace yet, or nothing for a full window")
    func pace() throws {
        func pace(_ used: Int, hours: Double, threshold: Int? = nil, forecast: String?) throws -> SubscriptionCard.Pace? {
            let thresholds = threshold.map { #"[{"source":"s","sevenDayThreshold":\#($0)}]"# } ?? "[]"
            return try card(funding([node("https://home.example", home: true, read([source("s", windows: [window(used, resetsInHours: hours, forecast: forecast)])]))], thresholds: thresholds)).window?.pace
        }
        // 84 hours in: half the week. The node says 40 % used is 80 % at the reset.
        let onPace = #"{"projectedAtReset":80,"hasPace":true,"status":"onPace"}"#
        #expect(try pace(40, hours: 84, forecast: onPace) == .expected(percent: 80))
        #expect(try pace(90, hours: 84, threshold: 50, forecast: #"{"projectedAtReset":180,"hasPace":true,"status":"willRunOut"}"#) == .over(threshold: 50))
        guard case .reachesThreshold(let percent, let at)? = try pace(40, hours: 84, threshold: 60, forecast: onPace) else { Issue.record("no threshold time"); return }
        #expect(percent == 60 && at == now.addingTimeInterval(42 * 3600))
        let runsOut = #"{"projectedAtReset":120,"fullAt":"\#(Timestamp.string(from: now.addingTimeInterval(56 * 3600)))","hasPace":true,"status":"willRunOut"}"#
        guard case .reachesLimit(let hit)? = try pace(60, hours: 84, forecast: runsOut) else { Issue.record("no limit time"); return }
        #expect(hit == now.addingTimeInterval(56 * 3600))
        #expect(try pace(100, hours: 84, forecast: #"{"projectedAtReset":100,"hasPace":true,"status":"willRunOut"}"#) == SubscriptionCard.Pace.none)
        #expect(try pace(0, hours: 84, forecast: #"{"projectedAtReset":0,"hasPace":false,"status":"onPace"}"#) == .noPace)
        #expect(try pace(5, hours: 167.9, forecast: #"{"projectedAtReset":5,"hasPace":false,"status":"onPace"}"#) == .noPace)
        // The node did not say whether there is a pace: the card says neither. A node that gave no forecast at all leaves the pace out.
        #expect(try pace(40, hours: 84, forecast: #"{"projectedAtReset":80,"status":"onPace"}"#) == SubscriptionCard.Pace.none)
        #expect(try pace(40, hours: 84, forecast: nil) == nil)
    }

    @Test("a reading from before the reset says nothing of the window now")
    func stale() throws {
        let answer = try funding([node("https://home.example", home: true, read([source("s", windows: [window(40, resetsInHours: -1)])]))])
        let window = try #require(try card(answer).window)
        #expect(window.isStale && window.pace == nil && window.used == 40)
    }

    @Test("the same subscription is named by the other node's label and the source's label when it was read, else by the ids the node gave")
    func sameAs() throws {
        let answer = try funding([
            node("https://home.example", home: true, read([source("max", windows: [window(1, resetsInHours: 100)], same: #"[{"origin":"https://b.example","source":"pro"},{"origin":"https://gone.example","source":"x"}]"#)])),
            node("https://b.example", read([source("pro", windows: [window(1, resetsInHours: 100)], same: #"[{"origin":"https://home.example","source":"max"}]"#)])),
        ])
        #expect(try card(answer).same.map { "\($0.node)/\($0.source)" } == ["label of https://b.example/PRO", "https://gone.example/x"])
        #expect(try card(answer, node: 1).same.map { "\($0.node)/\($0.source)" } == ["label of https://home.example/MAX"])
    }

    @Test("an id the answer does not name is drawn as a label is: a hidden character is a question mark")
    func sameAsFallbackIsShown() throws {
        let answer = try funding([node("https://home.example", home: true, read([source("max", windows: [window(1, resetsInHours: 100)], same: #"[{"origin":"https://g\u202E.example","source":"x\u202E"}]"#)]))])
        #expect(try card(answer).same.map { "\($0.node)/\($0.source)" } == ["https://g?.example/x?"])
    }

    @Test("a unit that spent nothing tells no subscription, one whose spend was not read does, and so does one with no spend at all; none where the node offers none")
    func access() throws {
        func reading(_ spent: Double) -> TeamReading {
            TeamReading(unit: "top", answer: BudgetStatus(weekStart: "2026-11-30", team: BudgetPart(capUsd: nil, spentUsd: spent, state: .ok), org: BudgetPart(capUsd: nil, spentUsd: spent, state: .ok)))
        }
        #expect(!UnitSubscriptionsAccess.isShown(funding: .available, spend: .ready([reading(0)])))
        #expect(UnitSubscriptionsAccess.isShown(funding: .available, spend: .ready([reading(3)])))
        #expect(UnitSubscriptionsAccess.isShown(funding: .available, spend: .ready([TeamReading(unit: "top", answer: nil)])))
        #expect(UnitSubscriptionsAccess.isShown(funding: .available, spend: .loading) && UnitSubscriptionsAccess.isShown(funding: .loading, spend: .none))
        #expect(!UnitSubscriptionsAccess.isShown(funding: .none, spend: .ready([reading(3)])))
        #expect(UnitSubscriptionsAccess.isShown(funding: .unknown, spend: .failed("down")))
    }
}
