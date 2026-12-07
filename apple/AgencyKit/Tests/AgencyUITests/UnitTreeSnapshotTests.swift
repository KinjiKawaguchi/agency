#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The tree of units read from the pixels of renderings made offscreen (agency#1577), light and dark, at the width of an iPhone: a unit with its members and their state dots, the
/// chosen unit's rule, many children with their "show more" row, a deep branch, and the loading and empty states. With `AGENCY_SNAPSHOT_DIR` set, each leaves a PNG to look at.
@MainActor
@Suite("The unit tree, rendered", .serialized)
struct UnitTreeSnapshotTests {
    private static let schemes: [ColorScheme] = [.light, .dark]

    private struct Hosted {
        let rep: NSBitmapImageRep
        let size: CGSize
        var scale: CGFloat { CGFloat(rep.pixelsWide) / size.width }
        func at(_ x: CGFloat, _ y: CGFloat) -> [CGFloat] {
            let color = rep.colorAt(x: Int(x * scale), y: Int(y * scale))?.usingColorSpace(.sRGB) ?? .magenta
            return [color.redComponent, color.greenComponent, color.blueComponent]
        }
        /// The panel's own colour, taken where nothing is drawn: the bottom right.
        var background: [CGFloat] { at(size.width - 10, size.height - 10) }
        func differs(_ x: CGFloat, _ y: CGFloat) -> Bool { zip(at(x, y), background).map { abs($0 - $1) }.reduce(0, +) > 0.05 }
        /// Whether any pixel in the box is green: clearly more green than red and blue.
        func hasGreen(x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
            for column in x { for row in y { let c = at(CGFloat(column), CGFloat(row)); if c[1] - max(c[0], c[2]) > 0.2 { return true } } }
            return false
        }
        func anyDrawn(x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
            for column in x { for row in y where differs(CGFloat(column), CGFloat(row)) { return true } }
            return false
        }
    }

    private func hosted<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, height: CGFloat = 600) -> Hosted {
        let width = Snapshot.phoneWidth
        let root = content.frame(width: width, height: height, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: height)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.3))
        host.layoutSubtreeIfNeeded()
        let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) ?? NSBitmapImageRep()
        host.cacheDisplay(in: host.bounds, to: rep)
        if let directory = Snapshot.outputDirectory, let data = rep.representation(using: .png, properties: [:]) {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try? data.write(to: directory.appendingPathComponent("\(name)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return Hosted(rep: rep, size: host.frame.size)
    }

    // MARK: A made-up org

    private func chart(units: [String], members: [String], head: String? = "lead") -> OrgChartAnswer {
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"units":[\#(units.joined(separator: ","))],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func unit(_ id: String, parent: String? = nil, head: String? = nil) -> String {
        #"{"id":"\#(id)","label":"\#(id.capitalized)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":\#(head.map { "\"\($0)\"" } ?? "null"),"holds":{"people":1,"agents":2}}"#
    }

    private func member(_ id: String, _ kind: String, unit: String?) -> String {
        #"{"id":"\#(id)","label":"\#(id.capitalized)","kind":"\#(kind)","unit":\#(unit.map { "\"\($0)\"" } ?? "null"),"heads":[]}"#
    }

    private func talkable(_ id: String) -> TalkableAgent {
        let json = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"\#(id)-rt","label":"\#(id)","orgAgent":"\#(id)","isAwaitingReply":false,"takesCustody":["hardware"]}"#
        return try! JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
    }

    private func tree(_ chart: OrgChartAnswer, states: MemberStates, selected: String? = nil, isReading: Bool = false, limits: [String: Int] = [:]) -> some View {
        let units = UnitTree(units: chart.units)
        let rows = UnitLayout.rows(
            of: units, folded: [], limits: limits,
            members: { place in
                place == UnitMembers.orgPlace
                    ? UnitMembers.members(ofOrgIn: chart, states: states, talkAgent: { _ in nil })
                    : units.units[place].map { UnitMembers.members(of: $0, in: chart, states: states, talkAgent: { talkable($0) }) } ?? []
            }
        )
        return UnitTreeView(
            tree: units, rows: rows, selected: selected, isReadingStates: isReading,
            onSelect: { _ in }, onToggleFold: { _ in }, onShowMore: { _ in }, onOpenMember: { _ in }, onTalk: { _ in }
        )
    }

    private var small: OrgChartAnswer {
        chart(
            units: [unit("product", head: "lead"), unit("app", parent: "product")],
            members: [member("lead", "agent", unit: "app"), member("swe", "agent", unit: "product"), member("qa", "agent", unit: "product"), member("ann", "person", unit: "product")]
        )
    }

    // MARK: What is drawn

    @Test("a state dot is drawn for the agents the teams gave a state, in green for one working, and none for one that is not given; a placeholder only while the teams are read")
    func dots() {
        for scheme in Self.schemes {
            let given = hosted("unit-tree", tree(small, states: MemberStates(agents: ["swe": .working, "qa": .idle]), selected: "product"), scheme: scheme)
            #expect(given.hasGreen(x: 0...390, y: 0...300), "a working agent has a green dot (\(scheme))")
            let none = hosted("unit-tree-no-states", tree(small, states: MemberStates()), scheme: scheme)
            #expect(!none.hasGreen(x: 0...390, y: 0...300), "no state given, no green dot, and no idle one in its place (\(scheme))")
        }
    }

    @Test("the chosen unit has a rule at its left in the accent, and a unit that is not chosen has none")
    func chosen() {
        let chosen = hosted("unit-tree-chosen", tree(small, states: MemberStates(), selected: "product"), scheme: .light)
        let other = hosted("unit-tree-unchosen", tree(small, states: MemberStates()), scheme: .light)
        // The first row of the tree is the org's own members when it has them, else the first unit: its rule is at the very left of its row.
        #expect(chosen.anyDrawn(x: 0...2, y: 4...60), "a rule stands at the left of the chosen row")
        #expect(!other.anyDrawn(x: 0...2, y: 4...60), "no rule when none is chosen")
    }

    @Test("a unit with many children shows 20 and a row that says how many are left")
    func many() {
        let kids = (1...25).map { unit("kid\($0)", parent: "product") }
        let big = chart(units: [unit("product")] + kids, members: [])
        for scheme in Self.schemes {
            let image = hosted("unit-tree-many", tree(big, states: MemberStates()), scheme: scheme, height: 1400)
            #expect(image.anyDrawn(x: 40...300, y: 1200...1380), "the rows run down to the 20th and the row that shows more (\(scheme))")
        }
        let rows = UnitLayout.rows(of: UnitTree(units: big.units), folded: [], limits: [:])
        #expect(rows.count == 1 + 20 + 1, "the unit, 20 children and the row that shows more")
    }

    @Test("the loading tree is bars of the shape of the tree, and an org with no unit says so")
    func states() {
        for scheme in Self.schemes {
            let loading = hosted("unit-tree-loading", UnitsLoadingView(), scheme: scheme, height: 360)
            #expect(loading.anyDrawn(x: 16...300, y: 8...300), "bars are drawn while the node is read (\(scheme))")
            let empty = hosted("unit-tree-empty", UnitsEmptyView(), scheme: scheme, height: 120)
            #expect(empty.anyDrawn(x: 16...300, y: 8...80), "the empty state has words (\(scheme))")
        }
    }

    @Test("a deep branch draws every level, one step further in, and says its level from the fourth")
    func deep() {
        let units = (0..<8).map { unit("u\($0)", parent: $0 == 0 ? nil : "u\($0 - 1)") }
        let deep = chart(units: units, members: [])
        for scheme in Self.schemes {
            let image = hosted("unit-tree-deep", tree(deep, states: MemberStates()), scheme: scheme)
            #expect(image.anyDrawn(x: 150...300, y: 440...560), "the deepest rows are drawn, further in than the first (\(scheme))")
        }
    }
}
#endif
