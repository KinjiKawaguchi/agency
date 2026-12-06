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
    private final class Source: UnitBudgetsSource, @unchecked Sendable {
        let rows: [UnitBudget]
        let isDown: Bool
        init(rows: [UnitBudget], isDown: Bool = false) { (self.rows, self.isDown) = (rows, isDown) }

        func about() async throws -> About { About(capabilities: ["unitBudgets"]) }
        func unitBudgets(org: String) async throws -> UnitBudgets {
            if isDown { throw NodeError.http(status: 503, message: "The node is not answering.") }
            return UnitBudgets(org: org, weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil), units: rows)
        }
    }

    private static let rows = [
        UnitBudget(unit: "within", capUsd: 500, spentUsd: 125.4, state: .ok),
        UnitBudget(unit: "warning", capUsd: 500, spentUsd: 430.25, state: .warning),
        UnitBudget(unit: "over", capUsd: 400, spentUsd: 1_260.5, state: .over),
        UnitBudget(unit: "none", capUsd: nil, spentUsd: 40, state: nil),
        UnitBudget(unit: "partial", capUsd: 400, spentUsd: 90, state: .ok, isPartial: true),
    ]

    private func store(_ source: Source, refreshed: Bool = true) async -> UnitBudgetsStore {
        let store = UnitBudgetsStore(source: source)
        if refreshed { await store.refresh(org: "acme") }
        return store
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

    @Test("the tab in each of its states: within the budget, near it, past it, with none, partly read, loading and failed")
    func states() async {
        let read = await store(Source(rows: Self.rows))
        let kinds: [(String, String, UnitBudgetsStore)] = [
            ("budget-within", "within", read), ("budget-warning", "warning", read), ("budget-over", "over", read),
            ("budget-none", "none", read), ("budget-partial", "partial", read),
            ("budget-loading", "within", await store(Source(rows: []), refreshed: false)),
            ("budget-failed", "within", await store(Source(rows: [], isDown: true))),
        ]
        for scheme in schemes {
            for width in widths {
                for (name, unit, store) in kinds {
                    let rep = capture("units-\(name)", UnitBudgetTab(store: store, org: "acme", unit: unit, onSignInAgain: {}), scheme: scheme, width: width, height: 520)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...300), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }
}
#endif
