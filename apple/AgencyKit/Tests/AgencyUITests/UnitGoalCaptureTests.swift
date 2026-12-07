#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The goal tab of a unit's page drawn from made-up targets and numbers (agency#1578), offscreen and never in an app: the goals with their numbers for the owner, the goals alone for a
/// viewer who does not own the org, the numbers loading and unread, and a unit with no goal; light and dark, on a phone and at a wide width. With `AGENCY_SNAPSHOT_DIR` set each leaves a
/// PNG to look at; the checks only say that the tab is drawn.
@MainActor
@Suite("The goal tab, rendered", .serialized)
struct UnitGoalCaptureTests {
    private final class Source: OutcomesSource, @unchecked Sendable {
        enum History { case entries, none, down }
        let isOwner: Bool
        let isDown: Bool
        let history: History
        init(isOwner: Bool = true, isDown: Bool = false, history: History = .entries) { (self.isOwner, self.isDown, self.history) = (isOwner, isDown, history) }

        func me() async throws -> Me {
            if isDown { throw NodeError.http(status: 503, message: nil) }
            let viewer = isOwner ? "owner" : "member"
            return try JSONDecoder().decode(Me.self, from: Data(#"""
            {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":\#(isOwner),"teams":[{"id":"app","label":"App","location":"local","viewer":"\#(viewer)"}]}]}
            """#.utf8))
        }
        func outcomes(org: String, days: Int) async throws -> Outcomes {
            // The numbers are the owner's: the node refuses them to anyone else, which leaves the org out of what the store may read.
            if !isOwner { throw NodeError.http(status: 403, message: nil) }
            func point(_ id: String, _ day: String, _ value: Double) -> String {
                #"{"kpi":"\#(id)","date":"\#(day)","value":\#(value),"source":{"kind":"manual"},"enteredAt":"2026-11-24T12:00:00Z","enteredBy":"owner"}"#
            }
            let revenue = #"{"kpi":{"id":"revenue","label":"Monthly revenue","kind":"business","unit":"money","currency":"JPY","goodWhen":"higher"},"points":[\#(point("revenue", "2026-10-05", 1_200_000)),\#(point("revenue", "2026-11-12", 1_800_000)),\#(point("revenue", "2026-11-27", 2_100_000))]}"#
            let activation = #"{"kpi":{"id":"activation","label":"Activation","kind":"product","unit":"percent","goodWhen":"higher"},"points":[\#(point("activation", "2026-10-20", 31.5)),\#(point("activation", "2026-11-25", 36))]}"#
            let json = #"{"org":"acme","days":90,"from":"2026-09-01","until":"2026-11-29","generatedAt":"2026-11-29T12:00:00Z","series":[\#(revenue),\#(activation)]}"#
            return try JSONDecoder().decode(Outcomes.self, from: Data(json.utf8))
        }
        func readings(org: String) async throws -> Readings { throw NodeError.http(status: 404, message: nil) }
        func evaluation(org: String, days: Int) async throws -> Evaluation { throw NodeError.http(status: 404, message: nil) }
        func enterNumber(org: String, input: ObservationInput) async throws -> KpiObservation { throw NodeError.http(status: 404, message: nil) }
        func numberHistory(org: String, kpi: String, limit: Int) async throws -> [KpiObservation] {
            switch history {
            case .none: return []
            case .down: throw NodeError.http(status: 503, message: "the node is down")
            case .entries:
                func entry(_ day: String, _ value: Double, _ at: String, note: String? = nil) -> String {
                    let note = note.map { #","note":"\#($0)""# } ?? ""
                    return #"{"kpi":"\#(kpi)","date":"\#(day)","value":\#(value),"source":{"kind":"manual"},"enteredAt":"\#(at)","enteredBy":"owner"\#(note)}"#
                }
                let list = [entry("2026-11-20", 44.5, "2026-11-22T09:00:00Z", note: "Corrected after the audit"), entry("2026-11-20", 41, "2026-11-21T09:00:00Z"), entry("2026-10-20", 31.5, "2026-10-21T09:00:00Z")]
                return try JSONDecoder().decode([KpiObservation].self, from: Data("[\(list.joined(separator: ","))]".utf8))
            }
        }
    }

    /// `dev` has a target for revenue and for activation; `app`, under it, one for activation only; `ops` has none.
    private static let chart: OrgChartAnswer = {
        func unit(_ id: String, _ label: String, parent: String?, targets: String?) -> String {
            let parent = parent.map { #","parent":"\#($0)""# } ?? ""
            return #"{"id":"\#(id)","label":"\#(label)","holds":{"people":0,"agents":0}\#(parent)\#(targets.map { #","targets":\#($0)"# } ?? "")}"#
        }
        let units = [
            unit("top", "Top", parent: nil, targets: nil),
            unit("dev", "Dev", parent: "top", targets: #"[{"kpi":"revenue","value":"3000000","by":"2027-06-30"},{"kpi":"activation","value":"50","by":"2027-03-31"}]"#),
            unit("app", "App", parent: "dev", targets: #"[{"kpi":"activation","value":"41.5","by":"2027-03-31"}]"#),
            unit("ops", "Ops", parent: "top", targets: nil),
        ]
        let kpis = #"[{"id":"revenue","label":"Monthly revenue","kind":"business","unit":"money","currency":"JPY","goodWhen":"higher"},{"id":"activation","label":"Activation","kind":"product","unit":"percent","goodWhen":"higher"}]"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(#"{"org":"acme","label":"Acme","version":3,"units":[\#(units.joined(separator: ","))],"members":[],"shape":2,"kpis":\#(kpis)}"#.utf8))
    }()

    private func store(_ source: Source, refreshed: Bool = true) async -> OutcomesStore {
        let store = OutcomesStore(source: source, retry: .never)
        if refreshed { await store.refresh() }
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

    @Test("the owner's numbers of a KPI: its history open with entries, with none, and unread, and the sheet that enters a number")
    func numbers() async throws {
        let kinds: [(String, Source.History)] = [("goal-history", .entries), ("goal-history-empty", .none), ("goal-history-unread", .down)]
        for scheme in schemes {
            for (name, history) in kinds {
                let owner = await store(Source(history: history))
                let activation = try #require(owner.goalNumbers(of: "activation", in: "acme")?.kpi)
                await owner.showHistory(org: "acme", kpi: activation)
                let tab = UnitGoalTab(chart: Self.chart, unit: "app", course: owner.goalCourse(of: "acme"), store: owner, org: "acme")
                let rep = capture("units-\(name)", tab, scheme: scheme, width: 390, height: 900)
                #expect(isDrawn(rep, x: 16...374, y: 16...300), "\(name) (\(scheme))")
            }
            let sheet = EnterNumberSheet(label: "Activation", unit: .percent, today: "2026-11-29") { _ in .problem(.value) }
            #expect(isDrawn(capture("units-goal-enter", sheet, scheme: scheme, width: 390, height: 420), x: 16...374, y: 16...200), "the sheet (\(scheme))")
        }
    }

    @Test("the tab in each of its states: with the owner's numbers, for a viewer without them, loading, unread, and a unit with no goal")
    func states() async {
        let owner = await store(Source())
        let others = await store(Source(isOwner: false))
        let loading = await store(Source(), refreshed: false)
        let down = await store(Source(isDown: true))
        let kinds: [(String, String, OutcomesStore)] = [
            ("goal-numbers", "app", owner), ("goal-no-numbers", "app", others), ("goal-loading", "app", loading), ("goal-unread", "app", down), ("goal-empty", "ops", owner),
        ]
        for scheme in schemes {
            for width in widths {
                for (name, unit, store) in kinds {
                    let tab = UnitGoalTab(chart: Self.chart, unit: unit, course: store.goalCourse(of: "acme"), store: store, org: "acme")
                    let rep = capture("units-\(name)", tab, scheme: scheme, width: width, height: 900)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...300), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }
}
#endif
