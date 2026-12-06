#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The budget tab of a unit's page drawn from made-up amounts (agency#1578), offscreen and never in an app: within the budget, a spend past it, a unit with no budget, a spend that is only a
/// lower bound, and the loading and failed states, light and dark, on a phone and at a wide width. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks only say that the tab is drawn.
@MainActor
@Suite("The budget tab, rendered", .serialized)
struct UnitBudgetCaptureTests {
    private final class Source: UnitBudgetsSource, TeamBudgetSource, @unchecked Sendable {
        let rows: [UnitBudget]
        let isDown: Bool
        let weeks: [String: String]
        let capabilities: [String]
        init(rows: [UnitBudget], isDown: Bool = false, weeks: [String: String] = [:], capabilities: [String] = ["unitBudgets", "budget"]) {
            (self.rows, self.isDown, self.weeks, self.capabilities) = (rows, isDown, weeks, capabilities)
        }

        func about() async throws -> About { About(capabilities: capabilities) }
        func unitBudgets(org: String) async throws -> UnitBudgets {
            if isDown { throw NodeError.http(status: 503, message: "The node is not answering.") }
            return UnitBudgets(org: org, weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil), units: rows)
        }
        func budget(org: String, team: String) async throws -> BudgetStatus {
            if isDown || team == "unreadable" { throw NodeError.http(status: 503, message: "The node is not answering.") }
            let spent = rows.first { $0.unit == team }?.spentUsd ?? 0
            let part = BudgetPart(capUsd: nil, spentUsd: spent, state: .ok)
            return BudgetStatus(weekStart: weeks[team] ?? "2026-11-30", team: part, org: part)
        }
    }

    private static func unit(_ id: String, _ label: String, parent: String? = nil, isTeam: Bool = true) -> ChartUnit {
        ChartUnit(id: id, label: label, parent: parent, team: isTeam ? ChartTeam(node: "https://node.example") : nil, holds: ChartHolds(people: 0, agents: 0))
    }

    /// `top` holds two units, `dev` (with `app` under it) and `ops`; `within`, `warning`, `over`, `none` and `partial` are single units for the weekly region.
    private static let tree = UnitTree(units: [
        unit("top", "Top"), unit("dev", "Dev", parent: "top"), unit("app", "App", parent: "dev"), unit("ops", "Ops", parent: "top"), unit("unreadable", "Unreadable", parent: "top"),
        unit("pool", "Pool"), unit("p1", "Pool one", parent: "pool"), unit("p2", "Pool two", parent: "pool"), unit("within", "Within"), unit("warning", "Warning"), unit("over", "Over"), unit("none", "None"), unit("partial", "Partial"),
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

    private func kit(_ source: Source, refreshed: Bool = true, unit: String) async -> (UnitBudgetsStore, TeamSpendStore) {
        let (budgets, spend) = (UnitBudgetsStore(source: source), TeamSpendStore(source: source))
        if refreshed {
            await budgets.refresh(org: "acme")
            await spend.refresh(org: "acme", unit: unit, teams: UnitTasksScope.teams(of: unit, in: Self.tree))
        }
        return (budgets, spend)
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
        var kinds: [(String, String, (UnitBudgetsStore, TeamSpendStore))] = []
        for unit in ["within", "warning", "over", "none", "partial"] { kinds.append(("budget-\(unit)", unit, await kit(full, unit: unit))) }
        kinds.append(("budget-breakdown", "top", await kit(full, unit: "top")))
        kinds.append(("budget-allocation-over", "pool", await kit(full, unit: "pool")))
        kinds.append(("budget-old-node", "top", await kit(oldNode, unit: "top")))
        kinds.append(("budget-weeks", "top", await kit(differing, unit: "top")))
        kinds.append(("budget-loading", "top", await kit(full, refreshed: false, unit: "top")))
        kinds.append(("budget-failed", "top", await kit(Source(rows: [], isDown: true), unit: "top")))
        for scheme in schemes {
            for width in widths {
                for (name, unit, stores) in kinds {
                    let tab = UnitBudgetTab(budgets: stores.0, spend: stores.1, org: "acme", unit: unit, tree: Self.tree, onOpenUnit: { _ in }, onSignInAgain: {})
                    let rep = capture("units-\(name)", tab, scheme: scheme, width: width, height: 640)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...300), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }
}
#endif
