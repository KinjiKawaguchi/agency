#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The results tab of a unit's page drawn from made-up numbers (agency#1578), offscreen and never in an app: the KPIs with a chart, a series with a negative number (a list), a KPI never
/// entered and one with a number only before the period; and the loading, empty and failed states, light and dark, on a phone and at a wide width. With `AGENCY_SNAPSHOT_DIR` set each
/// leaves a PNG to look at; the checks only say that the tab is drawn.
@MainActor
@Suite("The results tab, rendered", .serialized)
struct UnitResultsCaptureTests {
    private final class Source: OutcomesSource, @unchecked Sendable {
        let series: [String]
        let isDown: Bool
        init(series: [String], isDown: Bool = false) { (self.series, self.isDown) = (series, isDown) }

        func me() async throws -> Me {
            if isDown { throw NodeError.http(status: 503, message: nil) }
            return try JSONDecoder().decode(Me.self, from: Data(#"""
            {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
            """#.utf8))
        }
        func outcomes(org: String, days: Int) async throws -> Outcomes {
            let json = #"{"org":"acme","days":90,"from":"2026-09-01","until":"2026-11-29","generatedAt":"2026-11-29T12:00:00Z","series":[\#(series.joined(separator: ","))]}"#
            return try JSONDecoder().decode(Outcomes.self, from: Data(json.utf8))
        }
        func readings(org: String) async throws -> Readings { throw NodeError.http(status: 404, message: nil) }
        func evaluation(org: String, days: Int) async throws -> Evaluation { throw NodeError.http(status: 404, message: nil) }
        func enterNumber(org: String, input: ObservationInput) async throws -> KpiObservation { throw NodeError.http(status: 404, message: nil) }
        func numberHistory(org: String, kpi: String, limit: Int) async throws -> [KpiObservation] { [] }
    }

    private static func observation(_ id: String, _ day: String, _ value: Double) -> String {
        #"{"kpi":"\#(id)","date":"\#(day)","value":\#(value),"source":{"kind":"manual"},"enteredAt":"2026-11-24T12:00:00Z","enteredBy":"owner"}"#
    }

    private static func series(_ id: String, _ label: String, unit: String, points: [(String, Double)] = [], before: (String, Double)? = nil) -> String {
        let currency = unit == "money" ? #","currency":"JPY""# : ""
        let list = points.map { observation(id, $0.0, $0.1) }.joined(separator: ",")
        let beforeField = before.map { #","before":\#(observation(id, $0.0, $0.1))"# } ?? ""
        return #"{"kpi":{"id":"\#(id)","label":"\#(label)","kind":"business","unit":"\#(unit)"\#(currency),"goodWhen":"higher"},"points":[\#(list)]\#(beforeField)}"#
    }

    private static let everyKind = [
        series("revenue", "Monthly revenue", unit: "money", points: [("2026-10-05", 1_200_000), ("2026-10-20", 1_450_000), ("2026-11-12", 1_800_000), ("2026-11-27", 2_100_000)]),
        series("balance", "Balance change", unit: "count", points: [("2026-10-10", -40), ("2026-11-02", 15), ("2026-11-25", -5)]),
        series("churn", "Churn", unit: "percent"),
        series("nps", "Support score", unit: "count", before: ("2026-08-20", 42)),
    ]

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

    @Test("the tab in each of its states: numbers of every kind, loading, empty and failed")
    func states() async {
        let kinds: [(String, OutcomesStore)] = [
            ("results-kpis", await store(Source(series: Self.everyKind))),
            ("results-loading", await store(Source(series: []), refreshed: false)),
            ("results-empty", await store(Source(series: []))),
            ("results-failed", await store(Source(series: [], isDown: true))),
        ]
        for scheme in schemes {
            for width in widths {
                for (name, store) in kinds {
                    let rep = capture("units-\(name)", UnitResultsTab(store: store, org: "acme", onSignInAgain: {}), scheme: scheme, width: width, height: 760)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...300), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }
}
#endif
