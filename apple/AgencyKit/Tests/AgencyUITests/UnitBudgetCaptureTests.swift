#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The budget tab of a unit's page drawn from made-up amounts (agency#1578), offscreen and never in an app: within the budget, a spend past it, a unit with no budget, a spend that is only a
/// lower bound, and the loading and failed states, light and dark, on a phone and at a wide width. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks only say that the tab is drawn.
@MainActor
@Suite("The budget tab, rendered", .serialized)
struct UnitBudgetCaptureTests {
    private final class Source: UnitBudgetsSource, TeamBudgetSource, OrgFundingSource, UnitBudgetChangeSource, @unchecked Sendable {
        let rows: [UnitBudget]
        let isDown: Bool
        let weeks: [String: String]
        let capabilities: [String]
        /// Whether the viewer owns the org's root key, and the changes of the unit `dev` the node holds for the owner's signature (JSON of each).
        let isOwner: Bool
        let held: [String]
        init(
            rows: [UnitBudget], isDown: Bool = false, weeks: [String: String] = [:], capabilities: [String] = ["unitBudgets", "unitBudgetChanges", "budget", "orgProgress"], isOwner: Bool = false, held: [String] = []
        ) {
            (self.rows, self.isDown, self.weeks, self.capabilities, self.isOwner, self.held) = (rows, isDown, weeks, capabilities, isOwner, held)
        }

        func me() async throws -> Me {
            let json = #"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":\#(isOwner),"teams":[]}],"rootChanges":[\#(held.joined(separator: ","))]}"#
            return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
        }
        func setUnitBudget(org: String, unit: String, weeklyBudgetUsd: Int) async throws -> UnitBudgetChangeAnswer { throw NodeError.http(status: 500, message: nil) }
        func clearUnitBudget(org: String, unit: String) async throws -> UnitBudgetChangeAnswer { throw NodeError.http(status: 500, message: nil) }

        func about() async throws -> About { About(capabilities: capabilities) }
        func unitBudgets(org: String) async throws -> UnitBudgets {
            if isDown { throw NodeError.http(status: 503, message: "The node is not answering.") }
            return UnitBudgets(org: org, weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil), units: rows)
        }
        func orgFunding(org: String) async throws -> OrgFunding {
            if isDown { throw NodeError.http(status: 503, message: "The node is not answering.") }
            func at(_ hours: Double) -> String { Timestamp.string(from: Date().addingTimeInterval(hours * 3600)) }
            func window(_ used: Int, resetsInHours: Double) -> String { #"{"name":"sevenDay","lengthHours":168,"utilization":\#(used),"resetsAt":"\#(at(resetsInHours))"}"# }
            func node(_ origin: String, _ label: String, home: Bool = false, _ state: String) -> String {
                #"{"node":{"origin":"\#(origin)","label":"\#(label)"},"isHome":\#(home),\#(state)}"#
            }
            let home = #""state":"read","sources":[{"id":"max","label":"Max","kind":"subscription","windows":[\#(window(62, resetsInHours: 72))],"sameAs":[{"origin":"https://b.example","source":"pro"}]},{"id":"key","label":"Team key","kind":"apiKey","windows":[],"sameAs":[]}]"#
            let other = #""state":"read","sources":[{"id":"pro","label":"Pro","kind":"subscription","windows":[\#(window(30, resetsInHours: 120))],"sameAs":[{"origin":"https://node.example","source":"max"}]}]"#
            let json = #"{"funding":{"nodes":[\#(node("https://node.example", "This machine", home: true, home)),\#(node("https://b.example", "Studio", other)),"#
                + #"\#(node("https://c.example", "Office", #""state":"notShown""#)),\#(node("https://d.example", "Garage", #""state":"unreachable","reason":"no answer""#)),"#
                + #"\#(node("https://e.example", "Annex", #""state":"notOffered","release":"0.7.0""#))]},"thresholds":[{"source":"max","sevenDayThreshold":80}]}"#
            return try JSONDecoder().decode(OrgFunding.self, from: Data(json.utf8))
        }
        func budget(org: String, team: String) async throws -> BudgetStatus {
            if isDown || team == "unreadable" { throw NodeError.http(status: 503, message: "The node is not answering.") }
            let spent = rows.first { $0.unit == team }?.spentUsd ?? 0
            let part = BudgetPart(capUsd: nil, spentUsd: spent, state: .ok)
            return BudgetStatus(weekStart: weeks[team] ?? "2026-11-30", team: part, org: part)
        }
    }

    private static func unit(_ id: String, _ label: String, parent: String? = nil, node: String = "https://node.example") -> ChartUnit {
        ChartUnit(id: id, label: label, parent: parent, team: ChartTeam(node: node), holds: ChartHolds(people: 0, agents: 0))
    }

    /// `top` holds two units, `dev` (with `app` under it) and `ops`; `within`, `warning`, `over`, `none` and `partial` are single units for the weekly region.
    private static let tree = UnitTree(units: [
        unit("top", "Top"), unit("dev", "Dev", parent: "top"), unit("app", "App", parent: "dev", node: "https://b.example"), unit("ops", "Ops", parent: "top", node: "https://c.example"),
        unit("unreadable", "Unreadable", parent: "top", node: "https://d.example"),
        unit("pool", "Pool"), unit("p1", "Pool one", parent: "pool", node: "https://e.example"), unit("p2", "Pool two", parent: "pool"), unit("within", "Within"), unit("warning", "Warning"), unit("over", "Over"), unit("none", "None"), unit("partial", "Partial"),
    ])

    private static let rows = [
        UnitBudget(unit: "within", capUsd: 500, spentUsd: 125.4, state: .ok),
        UnitBudget(unit: "warning", capUsd: 500, spentUsd: 430.25, state: .warning),
        UnitBudget(unit: "over", capUsd: 400, spentUsd: 1_260.5, state: .over),
        UnitBudget(unit: "none", capUsd: nil, spentUsd: 40, state: nil),
        UnitBudget(unit: "partial", capUsd: 400, spentUsd: 90, state: .ok, isPartial: true),
        UnitBudget(unit: "top", capUsd: 2_000, spentUsd: 900, state: .ok, givenUsd: 1_500),
        UnitBudget(unit: "dev", capUsd: 1_000, spentUsd: 540, state: .ok),
        UnitBudget(unit: "app", capUsd: nil, spentUsd: 540, state: nil),
        UnitBudget(unit: "ops", capUsd: 500, spentUsd: 360, state: .ok),
        UnitBudget(unit: "unreadable", capUsd: nil, spentUsd: 0, state: nil),
        UnitBudget(unit: "pool", capUsd: 300, spentUsd: 100, state: .ok, givenUsd: 400, isExceeded: true),
        UnitBudget(unit: "p1", capUsd: 250, spentUsd: 60, state: .ok),
        UnitBudget(unit: "p2", capUsd: 150, spentUsd: 40, state: .ok),
    ]

    private func kit(_ source: Source, refreshed: Bool = true, unit: String) async -> UnitBudgetKit {
        let kit = UnitBudgetKit(budgets: UnitBudgetsStore(source: source), spend: TeamSpendStore(source: source), funding: OrgFundingStore(source: source), change: UnitBudgetChangeStore(source: source))
        if refreshed {
            await kit.budgets.refresh(org: "acme")
            await kit.spend.refresh(org: "acme", unit: unit, teams: UnitTasksScope.teams(of: unit, in: Self.tree))
            await kit.funding.refresh(org: "acme")
            await kit.change.refresh(org: "acme")
        }
        return kit
    }

    private var schemes: [ColorScheme] { Snapshot.outputDirectory == nil ? [.light] : [.light, .dark] }
    private var widths: [CGFloat] { Snapshot.outputDirectory == nil ? [390] : [390, 760] }

    private func capture<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat, height: CGFloat) -> NSBitmapImageRep {
        let root = content.frame(width: width, height: height, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: height)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.4))
        host.layoutSubtreeIfNeeded()
        let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) ?? NSBitmapImageRep()
        host.cacheDisplay(in: host.bounds, to: rep)
        if let directory = Snapshot.outputDirectory, let data = rep.representation(using: .png, properties: [:]) {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try? data.write(to: directory.appendingPathComponent("\(name)-\(Int(width))-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    private func isDrawn(_ rep: NSBitmapImageRep, x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
        func at(_ x: Int, _ y: Int) -> [CGFloat] {
            let color = rep.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) ?? .magenta
            return [color.redComponent, color.greenComponent, color.blueComponent]
        }
        let background = at(rep.pixelsWide - 10, rep.pixelsHigh - 10)
        for column in x { for row in y where zip(at(column, row), background).map({ abs($0 - $1) }).reduce(0, +) > 0.05 { return true } }
        return false
    }

    @Test("the tab in each of its states: within the budget, near it, past it, with none, partly read, the breakdown, an old node, loading and failed")
    func states() async {
        let full = Source(rows: Self.rows)
        let oldNode = Source(rows: Self.rows, capabilities: ["budget"])
        let differing = Source(rows: Self.rows, weeks: ["ops": "2026-11-23"])
        var kinds: [(String, String, UnitBudgetKit)] = []
        for unit in ["within", "warning", "over", "none", "partial"] { kinds.append(("budget-\(unit)", unit, await kit(full, unit: unit))) }
        kinds.append(("budget-breakdown", "top", await kit(full, unit: "top")))
        kinds.append(("budget-allocation-over", "pool", await kit(full, unit: "pool")))
        kinds.append(("budget-old-node", "top", await kit(oldNode, unit: "top")))
        kinds.append(("budget-weeks", "top", await kit(differing, unit: "top")))
        kinds.append(("budget-loading", "top", await kit(full, refreshed: false, unit: "top")))
        kinds.append(("budget-failed", "top", await kit(Source(rows: [], isDown: true), unit: "top")))
        for scheme in schemes {
            for width in widths {
                for (name, unit, kit) in kinds {
                    let tab = UnitBudgetTab(budgets: kit.budgets, spend: kit.spend, funding: kit.funding, change: kit.change, org: "acme", unit: unit, tree: Self.tree, onOpenUnit: { _ in }, onSignInAgain: {})
                    let rep = capture("units-\(name)", tab, scheme: scheme, width: width, height: 640)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...300), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }

    @Test("the subscriptions of the nodes a unit's teams run on: the home node with its line to watch, another node, one that is not shown, one that cannot be reached, one that does not offer it; and the tab with none")
    func subscriptions() async {
        let full = Source(rows: Self.rows)
        let cases: [(String, String, Source)] = [("budget-subscriptions", "top", full), ("budget-subscriptions-offer", "pool", full), ("budget-subscriptions-down", "top", Source(rows: Self.rows, isDown: true))]
        for scheme in schemes {
            for width in widths {
                for (name, unit, source) in cases {
                    let kit = await kit(source, unit: unit)
                    let tab = UnitBudgetTab(budgets: kit.budgets, spend: kit.spend, funding: kit.funding, change: kit.change, org: "acme", unit: unit, tree: Self.tree, onOpenUnit: { _ in }, onSignInAgain: {})
                    let rep = capture("units-\(name)", tab, scheme: scheme, width: width, height: 1_700)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...300), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }

    private static func held(_ id: String, _ kind: String, unit: String, budget: Int? = nil) -> String {
        let amount = budget.map { #","weeklyBudgetUsd":\#($0)"# } ?? ""
        return #"{"id":"\#(id)","org":"acme","what":"x","receivedAt":"2026-12-06T10:00:00Z","kind":"\#(kind)","unit":"\#(unit)"\#(amount)}"#
    }

    @Test("for the owner of the root key the weekly region has the button that opens the sheet, and what waits for the signature; for anyone else, nothing")
    func owner() async {
        let owner = Source(rows: Self.rows, isOwner: true)
        let waiting = Source(rows: Self.rows, isOwner: true, held: [Self.held("h1", "setUnitBudget", unit: "within", budget: 800)])
        let removing = Source(rows: Self.rows, isOwner: true, held: [Self.held("h2", "clearUnitBudget", unit: "within")])
        let cases: [(String, String, Source)] = [
            ("budget-owner-edit", "within", owner), ("budget-owner-set", "none", owner), ("budget-owner-waiting", "within", waiting), ("budget-owner-removing", "within", removing),
            ("budget-member", "within", Source(rows: Self.rows)),
        ]
        for scheme in schemes {
            for width in widths {
                for (name, unit, source) in cases {
                    let kit = await kit(source, unit: unit)
                    let tab = UnitBudgetTab(budgets: kit.budgets, spend: kit.spend, funding: kit.funding, change: kit.change, org: "acme", unit: unit, tree: Self.tree, onOpenUnit: { _ in }, onSignInAgain: {})
                    let rep = capture("units-\(name)", tab, scheme: scheme, width: width, height: 640)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...300), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
        let signed = Source(rows: Self.rows, isOwner: true)
        let kit = await kit(signed, unit: "within")
        #expect(kit.change.canChange(org: "acme"))
        let member = await self.kit(Source(rows: Self.rows), unit: "within")
        #expect(!member.change.canChange(org: "acme"))
    }

    @Test("the sheet: a budget to change with the unit above and the way to take it away, a unit with none, a draft that gives more than the unit above has, a draft that is no amount, and a refused change")
    func sheet() {
        let above = UnitBudgetDraft.Parent.budget(label: "Top", cap: 1_000, others: 200)
        let cases: [(String, Int?, UnitBudgetDraft.Parent, String?)] = [
            ("budget-sheet-edit", 500, above, nil), ("budget-sheet-set", nil, above, nil), ("budget-sheet-top", 500, .top, nil),
            ("budget-sheet-unset-parent", nil, .unset(label: "Top"), nil), ("budget-sheet-failed", 500, above, "このノードは、このチームの予算を変えられません。"),
        ]
        for scheme in schemes {
            for width in widths {
                for (name, current, parent, failure) in cases {
                    let sheet = UnitBudgetSheet(unitLabel: "Dev", current: current, parent: parent, failure: failure, isSending: false, onSend: { _ in }, onCancel: {})
                    let rep = capture("units-\(name)", sheet, scheme: scheme, width: width, height: 460)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...200), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }
}
#endif
