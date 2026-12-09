#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The screen of プラグイン at phone width: the ones that are on and the ones that can be turned on, a long unbroken name, the keys, a switch that is asked and one that failed, two orgs,
/// and the states before the answer and after a failure. Nothing is wider than the screen. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Plugins settings screen renderings", .serialized)
struct PluginsSettingsSnapshotTests {
    private func entry(_ id: String, _ label: String, reads: String, isOn: Bool, units: [(String, String)] = [], keys: String? = "") throws -> PluginEntry {
        let attached = units.map { #"{"org":"\#($0.0)","unit":"\#($0.1)"}"# }.joined(separator: ",")
        let keyField = keys.map { #","keys":[\#($0)]"# } ?? ""
        return try JSONDecoder().decode(
            PluginEntry.self, from: Data(#"{"id":"\#(id)","label":"\#(label)","reads":"\#(reads)","isOn":\#(isOn),"settings":[],"attachedTo":[\#(attached)]\#(keyField)}"#.utf8))
    }

    private func chart(_ org: String, _ label: String, _ units: [(String, String)]) -> OrgChartAnswer {
        OrgChartAnswer(org: org, label: label, version: 1, units: units.map { ChartUnit(id: $0.0, label: $0.1, holds: ChartHolds(people: 0, agents: 0)) }, members: [], shape: 2)
    }

    private func page(_ content: PluginsContent) -> some View {
        // The page's own scroll view draws nothing in a rendering: its content is drawn as it is laid out in it.
        VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
            SettingsHead(.plugins)
            content
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func catalog(_ plugins: [PluginEntry], charts: [OrgChartAnswer]) -> PluginsReading {
        .complete(PluginCatalog(plugins: plugins, names: PluginUnitNames(charts: charts)))
    }

    @Test("the plugins on and off, a long name, keys, a switch that is asked and one that failed, two orgs, and the states before the answer and after a failure")
    func drawn() throws {
        let maintenance = try entry("maint", "保守の状態", reads: "GitHub の警告と、依存の更新", isOn: true, units: [("acme", "oss")], keys: #"{"name":"GITHUB_TOKEN","isSet":true}"#)
        let deadline = try entry("deadline", "締め切りまで", reads: "このノードに書いた日付", isOn: true, units: [("acme", "lab")])
        let uptime = try entry("uptime", "動いているか", reads: "決めた URL に、5 分ごとにつなぐ", isOn: false)
        let sales = try entry("sales", "売上", reads: "決済サービス（鍵はノードに置く）", isOn: false, keys: #"{"name":"STRIPE_KEY","isSet":false}"#)
        let acme = chart("acme", "Acme", [("oss", "OSS"), ("lab", "研究室")])
        let long = try entry("long", UIFixtures.unbrokenID, reads: UIFixtures.unbrokenID, isOn: true, units: [("acme", "oss")])
        let unsure = try entry("unsure", "鍵を読めない", reads: "ノードが鍵を答えなかった", isOn: false, keys: nil)
        let two = try entry("two", "二つの組織に付いている", reads: "日付", isOn: true, units: [("acme", "oss"), ("lab", "x")])
        let states: [(String, PluginsContent)] = [
            ("plugins-sample", PluginsContent(reading: catalog([maintenance, deadline, uptime, sales], charts: [acme]), pending: [], failures: [:])),
            ("plugins-switching", PluginsContent(reading: catalog([maintenance, deadline, uptime, sales, unsure], charts: [acme]), pending: ["uptime"], failures: ["sales": .couldNotAnswer, "maint": .refused])),
            ("plugins-long", PluginsContent(reading: catalog([long, two], charts: [acme, chart("lab", "Lab", [("x", "実験台")])]), pending: [], failures: [:])),
            ("plugins-none-on", PluginsContent(reading: catalog([uptime], charts: []), pending: [], failures: [:])),
            ("plugins-all-on", PluginsContent(reading: catalog([deadline], charts: [acme]), pending: [], failures: [:])),
            ("plugins-loading", PluginsContent(reading: .loading, pending: [], failures: [:])),
            ("plugins-unreadable", PluginsContent(reading: .unreadable(failures: [ReadFailure(why: PluginsSettingsStore.noReason)]), pending: [], failures: [:])),
            ("plugins-failed", PluginsContent(reading: .unreadable(failures: [ReadFailure(why: "HTTP 502")]), pending: [], failures: [:])),
        ]
        for (name, content) in states {
            for scheme in [ColorScheme.light, .dark] {
                let result = Snapshot.capture(name, page(content), scheme: scheme)
                #expect(!result.png.isEmpty)
                #expect(result.size.width == Snapshot.phoneWidth, "\(name): \(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
            }
        }
    }
}
#endif
