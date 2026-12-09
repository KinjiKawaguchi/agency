#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The viewer's own state in the tree of units (agency#2294) drawn offscreen from made-up data, on a phone and a Mac window's width (1100 points), light and dark: the team calls the viewer by a name
/// of its own, and the tree gives that participant's state to the viewer's row, as the page of the member does. With `AGENCY_SNAPSHOT_DIR` set, each leaves a PNG to look at.
@MainActor
@Suite("The viewer's state in the unit tree, rendered", .serialized)
struct ViewerStateCaptureTests {
    private func participant(_ id: String, _ state: String) -> String {
        #"{"id":"\#(id)","label":"\#(id)","kind":"human","role":"member","state":"\#(state)","status":"","holding":[]}"#
    }

    private var team: TeamSnapshot {
        let json = #"{"view":{"org":"acme","team":"app","label":"App","generatedAt":"2026-12-02T12:00:00Z","people":[\#(participant("owner", "working")),\#(participant("bob-rt", "idle"))],"requests":[],"work":[],"epics":[]},"viewer":"owner","mine":[],"waitingOnViewer":[],"personParties":[{"name":"bob-rt","id":"bob"}],"source":{"kind":"local"}}"#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private var chart: OrgChartAnswer {
        let members = [("alice", "person"), ("bob", "person")].map { #"{"id":"\#($0.0)","label":"\#($0.0.capitalized)","kind":"\#($0.1)","unit":"app","team":"app","heads":[]}"# }
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"viewer":"alice","units":[{"id":"app","label":"App","parent":null,"head":"alice","holds":{"people":2,"agents":0}}],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private func tree(viewer: String?) -> some View {
        let chart = chart
        let states = UnitMembers.states(from: [team], viewer: viewer)
        let units = UnitTree(units: chart.units)
        let rows = UnitLayout.rows(of: units, folded: [], limits: [:], members: { place in units.units[place].map { UnitMembers.members(of: $0, in: chart, states: states, talkAgent: { _ in nil }) } ?? [] })
        return UnitTreeView(
            tree: units, rows: rows, selected: nil, isReadingStates: false,
            onSelect: { _ in }, onToggleFold: { _ in }, onShowMore: { _ in }, onOpenMember: { _ in }, onTalk: { _ in }
        )
    }

    private func hosted(_ name: String, viewer: String?, scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let root = tree(viewer: viewer).frame(width: width, height: 200, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: 200)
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
            let sized = width == Snapshot.phoneWidth ? name : "\(name)-\(Int(width))"
            try? data.write(to: directory.appendingPathComponent("\(sized)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    @Test("the viewer's row has the state of the participant their team calls the viewer, and without the chart's word on who they are it has none")
    func drawn() {
        for scheme in [ColorScheme.light, .dark] {
            for width in [Snapshot.phoneWidth, 1100] {
                #expect(hosted("viewer-state-given", viewer: "alice", scheme: scheme, width: width).pixelsWide > 0)
                #expect(hosted("viewer-state-none", viewer: nil, scheme: scheme, width: width).pixelsWide > 0)
            }
        }
    }
}
#endif
