#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

private final class CatalogSource: UnitPluginsSource, @unchecked Sendable {
    func about() async throws -> About { About(capabilities: ["plugins"]) }
    func orgPlugins(org: String) async throws -> OrgPlugins { throw NodeError.http(status: 500, message: nil) }
    func unitPlugins(org: String, unit: String) async throws -> UnitPlugins { throw NodeError.http(status: 500, message: nil) }
    func attachPlugin(org: String, unit: String, plugin: String, input: PluginAttachInput) async throws -> PluginAttachment { throw NodeError.http(status: 500, message: nil) }
    func detachPlugin(org: String, unit: String, plugin: String) async throws {}

    func plugins() async throws -> PluginList {
        try JSONDecoder().decode(PluginList.self, from: Data(#"""
        {"plugins":[
          {"id":"maintenance","label":"リポジトリの状態","reads":"GitHub（セキュリティ警告と、依存の更新のプルリクエスト）","isOn":true,"settings":[],"attachedTo":[{"org":"acme","unit":"app"}]},
          {"id":"deadline","label":"期限まで","reads":"このノードに書いた日付","isOn":true,"settings":[{"name":"date","label":"日付","kind":"text","default":"2027-03-31"}],"attachedTo":[]},
          {"id":"uptime","label":"応答しているか","reads":"決めた URL に、5 分ごとにつなぐ","isOn":true,"settings":[{"name":"url","label":"URL","kind":"url"}],"attachedTo":[]},
          {"id":"stopped","label":"止めてある連携","reads":"読みません","isOn":false,"settings":[],"attachedTo":[]}]}
        """#.utf8))
    }
}

/// The plugin panels, the rules and the mark in the org tree, drawn from made-up reads (the repositories are the mock's) at an iPhone's and a Mac window's width, light and dark. With
/// `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at; the checks say that it is drawn and never widens the screen.
@MainActor
@Suite("Plugin renderings", .serialized)
struct PluginCaptureTests {
    private let widths: [CGFloat] = [Snapshot.phoneWidth, 820]

    private func panel(state: String = "ok", reason: String? = nil, unit: String = "app", readAt: String? = "2026-12-06T12:10:00Z", parts: Bool = true, rules: String = "[]") -> Panel {
        let table = #"{"type":"table","columns":["リポジトリ","脆弱性の警告","依存の更新","最後の更新"],"rows":[["acme-py","読めません（セキュリティ警告がオフです）","5 件（いちばん古いのは 198 日前）","12/2"],["acme-js","重大 2 · 高 14 · 中 16 · 低 5","4 件（いちばん古いのは 38 日前）","11/2"],["widget-core","なし","2 件（いちばん古いのは 16 日前）","11/26"],["lab-notes","なし","なし","12/5"]],"tones":[{"row":0,"column":1,"tone":"warn"},{"row":0,"column":2,"tone":"warn"},{"row":1,"column":1,"tone":"warn"},{"row":2,"column":1,"tone":"good"},{"row":3,"column":1,"tone":"good"},{"row":3,"column":2,"tone":"good"}]}"#
        let summary = #"{"type":"text","text":"リポジトリ 4 つ、決まりを守れていない 3 つ","tone":"warn"}"#
        let reasonMember = reason.map { #","reason":"\#($0)""# } ?? ""
        let readMember = readAt.map { #","readAt":"\#($0)""# } ?? ""
        let body = parts ? #","parts":[\#(summary),\#(table)]"# : ""
        return try! JSONDecoder().decode(Panel.self, from: Data(#"{"plugin":"maintenance","label":"リポジトリの状態","reads":"GitHub（セキュリティ警告と、依存の更新のプルリクエスト）","unit":"\#(unit)","everySeconds":3600,"state":"\#(state)"\#(reasonMember)\#(readMember)\#(body),"rules":\#(rules)\#(unit == "app" ? #","onBroken":["mark"],"limits":[]"# : "")}"#.utf8))
    }

    private func view(_ panel: Panel, isReference: Bool = false) -> some View {
        PluginPanelView(panel: panel, isReference: isReference, attachedTo: "App", onSettings: isReference ? nil : {}, onDetach: { nil }).padding(Theme.gutter)
    }

    private func expectFits(_ result: Snapshot.Result, _ name: String, width: CGFloat) {
        #expect(!result.png.isEmpty, "\(name) was not drawn")
        #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the screen is \(width)")
    }

    private let kept = #"[{"rule":"a","label":"重大・高の脆弱性の警告を 0 件にする","kind":"atMost","unit":"count","state":"broken","measure":"16","limit":"0"},{"rule":"b","label":"依存の更新のプルリクエストを 7 日以上ためない","kind":"atMost","unit":"seconds","state":"broken","measure":"17107200","limit":"604800"}]"#

    @Test("a panel under its head in the states the node gives, and one that is attached to a unit above")
    func panels() {
        #expect(panel().parts.count == 2, "the summary and the table are both read")
        let cases: [(String, Panel, Bool)] = [
            ("plugin-panel-ok", panel(rules: kept), false), ("plugin-panel-reference", panel(rules: kept), true),
            ("plugin-panel-waiting", panel(state: "waiting", readAt: nil, parts: false, rules: kept), false),
            ("plugin-panel-stale", panel(state: "stale", rules: kept), false),
            ("plugin-panel-unreadable", panel(state: "unreadable", reason: "keyMissing", readAt: nil, parts: false, rules: kept), false),
        ]
        for (name, one, isReference) in cases {
            for scheme in [ColorScheme.light, .dark] {
                for width in widths { expectFits(Snapshot.capture(name, view(one, isReference: isReference), scheme: scheme, width: width), name, width: width) }
            }
        }
    }

    private func rule(_ id: String, _ label: String, _ state: String, unit: String = "count", measure: String? = nil, limit: String? = nil, beyond: String? = nil) -> PanelRules.RuleToKeep {
        let figures = (measure.map { #","measure":"\#($0)""# } ?? "") + (limit.map { #","limit":"\#($0)""# } ?? "") + (beyond.map { #","beyond":\#($0)"# } ?? "")
        let one = try! JSONDecoder().decode(PanelRule.self, from: Data(#"{"rule":"\#(id)","label":"\#(label)","kind":"atMost","unit":"\#(unit)","state":"\#(state)"\#(figures)}"#.utf8))
        return PanelRules.RuleToKeep(plugin: "maintenance", pluginLabel: "リポジトリの状態", attachedTo: "app", isReference: false, rule: one, standing: PanelRules.standing(of: one))
    }

    @Test("the rules of a unit, one row each in the node's four states, with and without targets above them")
    func rules() {
        let rows = [
            rule("a", "重大・高の脆弱性の警告が 0 件", "ok", measure: "0", limit: "0"),
            rule("b", "依存の更新を 7 日以上ためない", "broken", unit: "seconds", measure: "17107200", limit: "604800", beyond: #"{"count":2,"items":["acme-py","acme-js"]}"#),
            rule("e", "古いブランチを 5 本以上ためない", "broken", measure: "12", limit: "5", beyond: #"{"count":14,"items":["acme-py","acme-js","widget-core"]}"#),
            rule("f", "ためた下書きを 3 件までにする", "broken", measure: "4", limit: "3"),
            rule("c", "返事待ちの依頼の数", "off"), rule("d", "応答した割合", "unknown", unit: "percent"),
        ]
        for hasTargets in [false, true] {
            for scheme in [ColorScheme.light, .dark] {
                for width in widths {
                    let section = PluginRulesSection(rules: rows, hasTargets: hasTargets, label: { $0 }).padding(Theme.gutter)
                    expectFits(Snapshot.capture(hasTargets ? "plugin-rules-with-targets" : "plugin-rules", section, scheme: scheme, width: width), "rules", width: width)
                }
            }
        }
    }

    @Test("the mark beside a unit whose plugin breaks a rule, and none on the others")
    func mark() {
        func unit(_ id: String, _ label: String) -> ChartUnit { try! JSONDecoder().decode(ChartUnit.self, from: Data(#"{"id":"\#(id)","label":"\#(label)","parent":null,"head":null,"holds":{"people":1,"agents":2}}"#.utf8)) }
        for scheme in [ColorScheme.light, .dark] {
            let rows = VStack(alignment: .leading, spacing: 0) {
                UnitNodeRow(unit: unit("product", "Product"), depth: 0, hasChildren: true, isOpen: true, isSelected: false, onSelect: {}, onToggleFold: {})
                UnitNodeRow(unit: unit("app", "App"), depth: 1, hasChildren: true, isOpen: true, isSelected: true, isMarked: true, onSelect: {}, onToggleFold: {})
                UnitNodeRow(unit: unit("dev", "Development"), depth: 2, hasChildren: false, isOpen: false, isSelected: false, onSelect: {}, onToggleFold: {})
            }
            expectFits(Snapshot.capture("plugin-tree-mark", rows.padding(Theme.gutter), scheme: scheme), "mark", width: Snapshot.phoneWidth)
        }
    }

    @Test("the sheet that adds a plugin: those that can be chosen, one that is attached already, and no list at all")
    func sheet() async {
        let store = UnitPluginsStore(source: CatalogSource())
        await store.loadCatalog()
        for scheme in [ColorScheme.light, .dark] {
            for width in widths {
                let sheet = AddPluginSheet(store: store, org: "acme", unit: "app", unitLabel: "App", plugins: store.attachable).roundControls()
                let drawn = hosted("plugin-add-sheet", sheet, scheme: scheme, width: width)
                #expect(drawn.pixelsWide > 0 && drawn.pixelsHigh > 0, "the sheet was not drawn")
            }
        }
    }

    @Test("the settings of a plugin: the interval chosen from the mock's two, and the mark")
    func settingsSheet() async throws {
        let store = UnitPluginsStore(source: CatalogSource())
        let held = try panel(rules: kept)
        let draft = try #require(PluginSettingsDraft(panel: held, in: "app"))
        for scheme in [ColorScheme.light, .dark] {
            for width in widths {
                let sheet = PluginSettingsSheet(store: store, org: "acme", unit: "app", plugin: "maintenance", name: held.label, draft: draft).roundControls()
                let drawn = hosted("plugin-settings-sheet", sheet, scheme: scheme, width: width)
                #expect(drawn.pixelsWide > 0 && drawn.pixelsHigh > 0, "the sheet was not drawn")
            }
        }
    }

    private func hosted<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let height: CGFloat = 420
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
}
#endif
